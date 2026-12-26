//! A status bar in a kitten panel, made of modules: programs that print their blocks and read clicks as i3bar's
//! status_command does (module/src/lib.rs has the protocol). The bar starts them, draws the left, center and right
//! ones, and sends each its clicks.
//!
//! The kitstatus script runs it in a panel per display: bar <config.json> <display name>.
//! `bar --panel <config.json>` prints the panel's start height in px and its font size in pt.

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "sway.rs")]
mod platform;

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

use serde_json::{json, Value};

pub enum Event {
    /// A module started; clicks go to its stdin.
    Started(usize, ChildStdin),
    Blocks(usize, Vec<Block>),
    /// Mouse reports, as they come from the terminal.
    Input(String),
    Resized,
    /// The displays changed; the service opens one panel per current display again.
    DisplaysChanged,
}

/// A config or module colour as an SGR colour spec: a palette index, "#rrggbb", or None for the window's own colour.
fn colour(c: &Value) -> Option<String> {
    if let Some(n) = c.as_u64() {
        return Some(format!("5;{n}"));
    }
    let hex = c.as_str()?.strip_prefix('#')?;
    let byte = |i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some(format!("2;{};{};{}", byte(0)?, byte(2)?, byte(4)?))
}

fn sgr(fg: Option<&str>, bg: Option<&str>, bold: bool) -> String {
    let fg = fg.map_or_else(|| "39".to_string(), |c| format!("38;{c}"));
    let bg = bg.map_or_else(|| "49".to_string(), |c| format!("48;{c}"));
    format!("\x1b[0;{}{fg};{bg}m", if bold { "1;" } else { "" })
}

struct Colors {
    resources: Option<String>,
    warning: (Option<String>, Option<String>),
    critical: (Option<String>, Option<String>),
}

impl Colors {
    fn new(c: &Value) -> Self {
        let pair = |v: &Value| (colour(&v["fg"]), colour(&v["bg"]));
        Colors { resources: colour(&c["resources"]), warning: pair(&c["warning"]), critical: pair(&c["critical"]) }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    text: String,
    fg: Option<String>,
    bg: Option<String>,
    warning: bool,
    critical: bool,
    bold: bool,
    /// Shares the block before it, without a separator.
    joined: bool,
    /// What a click on it sends, without the button.
    click: Value,
}

impl Block {
    /// Blocks without a colour of their own sit on the window's background.
    fn style(&self, c: &Colors) -> String {
        if self.critical {
            return sgr(c.critical.0.as_deref(), c.critical.1.as_deref(), true);
        }
        if self.warning {
            return sgr(c.warning.0.as_deref(), c.warning.1.as_deref(), self.bold);
        }
        sgr(self.fg.as_ref().or(c.resources.as_ref()).map(String::as_str), self.bg.as_deref(), self.bold)
    }
}

/// The text of a block: without control characters, and for Pango markup without its tags and entities.
fn plain(block: &Value) -> String {
    let text: String = block["full_text"].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).collect();
    if block["markup"] != "pango" {
        return text;
    }
    let mut out = String::new();
    for (i, part) in text.split('<').enumerate() {
        out += if i == 0 { part } else { part.split_once('>').map_or("", |(_, rest)| rest) };
    }
    for (entity, c) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&apos;", "'"), ("&amp;", "&")] {
        out = out.replace(entity, c);
    }
    out.trim().to_string() // some modules pad their blocks themselves
}

/// A module's line; None for the header and the opening bracket of i3bar's endless array.
fn parse(line: &str) -> Option<Vec<Block>> {
    let Value::Array(items) = serde_json::from_str(line.trim().trim_matches(',')).ok()? else { return None };
    let mut joined = false;
    let mut blocks = Vec::new();
    for item in items {
        let text = plain(&item);
        if text.is_empty() {
            continue;
        }
        blocks.push(Block {
            text,
            fg: colour(&item["color"]),
            bg: colour(&item["background"]),
            warning: item["warning"] == true,
            critical: item["urgent"] == true,
            bold: item["bold"] == true,
            joined,
            click: ["name", "instance"].into_iter().filter(|k| !item[k].is_null()).map(|k| (k, item[k].clone())).collect(),
        });
        joined = item["separator"] == false;
    }
    Some(blocks)
}

/// The blocks of one side with a | between them, their width in cells, and each block's cells (start, end).
fn render<'a>(blocks: impl IntoIterator<Item = &'a Block>, c: &Colors) -> (String, usize, Vec<(usize, usize)>) {
    let (mut out, mut width, mut spans) = (String::new(), 0, Vec::new());
    for block in blocks {
        if !block.joined && !out.is_empty() {
            out += &(sgr(c.resources.as_deref(), None, false) + "|");
            width += 1;
        }
        let start = width;
        let pad = if block.joined { "" } else { " " };
        out += &format!("{}{pad}{} ", block.style(c), block.text);
        width += pad.len() + block.text.chars().count() + 1;
        spans.push((start, width));
    }
    (out + "\x1b[m", width, spans)
}

/// A name without a slash is a module beside the bar's own program.
fn program(name: &str) -> PathBuf {
    if name.contains('/') { name.into() } else { std::env::current_exe().unwrap_or_default().with_file_name(name) }
}

/// Runs a module for as long as the bar lives, and starts it again 5 s after it ends.
fn run_module(id: usize, argv: Vec<String>, display: String, tx: Sender<Event>) {
    loop {
        let child = Command::new(program(&argv[0]))
            .args(&argv[1..])
            .env("KITSTATUS_OUTPUT", &display)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()) // the panel is its terminal
            .spawn();
        if let Ok(mut child) = child {
            let _ = tx.send(Event::Started(id, child.stdin.take().expect("piped")));
            for line in BufReader::new(child.stdout.take().expect("piped")).lines().map_while(Result::ok) {
                if let Some(blocks) = parse(&line) {
                    let _ = tx.send(Event::Blocks(id, blocks));
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            let _ = tx.send(Event::Blocks(id, Vec::new()));
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

/// The tty's size; zeroed when stdout is not a tty.
fn winsize() -> libc::winsize {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) };
    ws
}

static RESIZE_PIPE: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_resize(_: libc::c_int) {
    unsafe { libc::write(RESIZE_PIPE.load(Ordering::Relaxed), c"w".as_ptr().cast(), 1) };
}

/// Sends every SIGWINCH as an event, through a pipe as a signal handler can do little else.
fn watch_resize(tx: Sender<Event>) {
    let mut fds = [0; 2];
    unsafe {
        libc::pipe(fds.as_mut_ptr());
        RESIZE_PIPE.store(fds[1], Ordering::Relaxed);
        for fd in fds {
            libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        }
        libc::signal(libc::SIGWINCH, on_resize as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }
    std::thread::spawn(move || {
        while unsafe { libc::read(fds[0], [0u8; 64].as_mut_ptr().cast(), 64) } > 0 {
            let _ = tx.send(Event::Resized);
        }
    });
}

/// The smallest panel height in px kitty accepts on every display. kitty checks a new panel against
/// one cell (ceil(font * 1.25 * scale) px) at the scale of the screen it opens on, which can be the
/// densest one, while the px count is scaled by the panel's own display, which can be the least dense.
fn start_px(height: f64, font: f64, scales: &[f64]) -> f64 {
    let (lo, hi) = scales.iter().fold((f64::MAX, 1f64), |(lo, hi), &s| (lo.min(s), hi.max(s)));
    let lo = if scales.is_empty() { 1.0 } else { lo };
    height.max(((font * 1.25 * hi).ceil() + 1.0) / lo).ceil()
}

/// Whether the bar must end so the service opens one per current display: the display names differ from
/// `old`, or `display` is not among them. An empty `new` (the window manager not running) never ends it.
fn displays_moved(old: &[String], new: &[String], display: &str) -> bool {
    if new.is_empty() {
        return false;
    }
    (!display.is_empty() && !new.iter().any(|n| n == display)) || (!old.is_empty() && old != new)
}

/// (button, column) of the presses in SGR mouse reports, ESC [ < button ; column ; row, then M for a
/// press and m for a release. The wheel's 64 and 65 become i3bar's 4 and 5.
fn presses(s: &str) -> Vec<(u64, usize)> {
    s.split("\x1b[<")
        .filter_map(|r| {
            let end = r.find(['M', 'm'])?;
            let mut fields = r[..end].split(';');
            let button = match fields.next()?.parse().ok()? {
                b @ 0..=2 => b + 1,
                b @ 64..=65 => b - 60,
                _ => return None,
            };
            let column = fields.next()?.parse().ok()?;
            r[end..].starts_with('M').then_some((button, column))
        })
        .collect()
}

struct Slot {
    side: usize, // an index in SIDES
    stdin: Option<ChildStdin>,
    blocks: Vec<Block>,
}

const SIDES: [&str; 3] = ["left", "center", "right"];

/// The cells of a drawn block (first, last column), and the module and the event a click on it goes to.
type Target = (usize, usize, usize, Value);

/// The bar's line for a width of `cols`, and its click targets.
fn draw(slots: &[Slot], c: &Colors, cols: usize) -> (String, Vec<Target>) {
    let mut line = "\r\x1b[K".to_string();
    let mut targets = Vec::new();
    let sides = [0, 1, 2].map(|side| {
        let on_side = slots.iter().enumerate().filter(|(_, s)| s.side == side);
        let blocks: Vec<(usize, &Block)> = on_side.flat_map(|(id, s)| s.blocks.iter().map(move |b| (id, b))).collect();
        (render(blocks.iter().map(|b| b.1), c), blocks)
    });
    let [left, center, right] = [0, 1, 2].map(|side| sides[side].0.1);
    let right_start = cols.saturating_sub(right);
    // The center gives way to a wide right side, down to the end of the left one.
    let center_start = (cols.saturating_sub(center) / 2).min(right_start.saturating_sub(center)).max(left);
    for (((text, _, spans), blocks), start) in sides.into_iter().zip([0, center_start, right_start]) {
        let col = 1 + start;
        line += &format!("\x1b[{col}G{text}");
        let cells = spans.into_iter().zip(blocks).map(|((a, b), (id, block))| (col + a, col + b - 1, id, block.click.clone()));
        // The later sides are drawn over the others when the bar is too narrow, so their cells come first.
        targets.splice(0..0, cells);
    }
    (line, targets)
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let panel = args.next_if_eq("--panel").is_some();
    let path = args.next().expect("usage: bar [--panel] <config.json> [display]");
    let display = args.next().unwrap_or_default(); // this panel's, from --output-name
    let config: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("config.json readable"))
        .expect("config.json is JSON");
    let number = |k: &str| config[k].as_f64().unwrap_or_else(|| panic!("{k} is a number"));
    let height = number("height");
    if panel {
        let font = number("resourcesFont");
        println!("{} {font}", start_px(height, font, &platform::scales()));
        return;
    }
    let (tx, rx) = channel();
    watch_resize(tx.clone()); // before anything else, so no resize is missed
    // home-manager reloads kitty with "pkill -USR1 kitty", which can also hit this process.
    unsafe { libc::signal(libc::SIGUSR1, libc::SIG_IGN) };
    // kitty's remote control escape; the window shrinks itself from the start height to the real one.
    let resize = format!(
        "\x1bP@kitty-cmd{}\x1b\\",
        json!({"cmd": "resize-os-window", "version": [0, 51, 1], "no_response": true, "payload": {
            "action": "os-panel", "incremental": true, "self": true, "os_panel": [format!("lines={height}px")]}})
    );
    let c = Colors::new(&config["colors"]);

    let mut slots = Vec::new();
    for (side, name) in SIDES.iter().enumerate() {
        for argv in config[name].as_array().expect("left, center and right are lists of commands") {
            let argv: Vec<String> = serde_json::from_value(argv.clone()).expect("a command is a list of strings");
            let (id, display, tx) = (slots.len(), display.clone(), tx.clone());
            slots.push(Slot { side, stdin: None, blocks: Vec::new() });
            std::thread::spawn(move || run_module(id, argv, display, tx));
        }
    }
    platform::watch_displays(display, tx.clone());

    let mut stdout = io::stdout().lock();
    let mut print = |s: &str| {
        if stdout.write_all(s.as_bytes()).and_then(|_| stdout.flush()).is_err() {
            std::process::exit(1); // the panel is gone
        }
    };
    print("\x1b[?25l\x1b[?7l\x1b[?1000h\x1b[?1006h"); // no cursor, no line wrap, SGR mouse reports
    // Mouse reports arrive on stdin as they come, without echo or waiting for a line end.
    unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        libc::tcgetattr(0, &mut t);
        t.c_lflag &= !(libc::ICANON | libc::ECHO);
        libc::tcsetattr(0, libc::TCSANOW, &t);
    }
    std::thread::spawn(move || {
        let mut buf = [0u8; 1024];
        while let Ok(n @ 1..) = io::stdin().read(&mut buf) {
            let _ = tx.send(Event::Input(String::from_utf8_lossy(&buf[..n]).into_owned()));
        }
        std::process::exit(1); // the panel is gone
    });

    let mut targets: Vec<Target> = Vec::new();
    let mut shown = String::new();
    while let Ok(first) = rx.recv() {
        let mut resized = false;
        for event in [first].into_iter().chain(rx.try_iter()) {
            match event {
                Event::Started(id, stdin) => {
                    unsafe { libc::fcntl(stdin.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
                    slots[id].stdin = Some(stdin);
                }
                Event::Blocks(id, blocks) => slots[id].blocks = blocks,
                Event::DisplaysChanged => std::process::exit(0),
                Event::Resized => resized = true,
                Event::Input(s) => {
                    for (button, x) in presses(&s) {
                        let Some((_, _, id, click)) = targets.iter().find(|t| (t.0..=t.1).contains(&x)) else { continue };
                        if let Some(stdin) = &mut slots[*id].stdin {
                            let mut click = click.clone();
                            click["button"] = button.into();
                            // Lost when the module just ended, or does not read its clicks and the pipe is full.
                            let _ = stdin.write_all(format!("{click}\n").as_bytes());
                        }
                    }
                }
            }
        }
        let ws = winsize();
        // Sent at startup, while the window is kitty's placeholder, it is refused and kitty then ignores
        // the same request; the first resize is the panel at its start height.
        if cfg!(target_os = "macos") && resized && ws.ws_row > 1 {
            print(&resize);
        }
        let line;
        (line, targets) = draw(&slots, &c, if ws.ws_col > 0 { ws.ws_col as usize } else { 80 });
        if resized || line != shown {
            print(&line);
            shown = line;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors() -> Colors {
        Colors::new(&json!({
            "resources": null,
            "warning": {"fg": 0, "bg": 3},
            "critical": {"fg": 15, "bg": "#ff8000"},
        }))
    }

    #[test]
    fn colour_specs() {
        assert_eq!(colour(&json!(null)), None);
        assert_eq!(colour(&json!(3)), Some("5;3".into()));
        assert_eq!(colour(&json!("#ff8000")), Some("2;255;128;0".into()));
        assert_eq!(colour(&json!("#FF8000FF")), Some("2;255;128;0".into())); // some modules add the alpha
        assert_eq!(colour(&json!("#ff")), None);
    }

    #[test]
    fn i3bar_lines() {
        assert_eq!(parse(r#"{"version": 1, "click_events": true}"#), None);
        assert_eq!(parse("["), None);
        let blocks = parse(
            r#"[{"full_text":" <span size='120%'>C</span> 5% &amp;lt; ","markup":"pango","separator":false,"instance":"0:"},{"full_text":""},{"full_text":"a<b\t"}],"#,
        )
        .unwrap();
        assert_eq!(blocks.iter().map(|b| (b.text.as_str(), b.joined)).collect::<Vec<_>>(), [("C 5% &lt;", false), ("a<b", true)]);
        assert_eq!(blocks[0].click, json!({"instance": "0:"}));
    }

    #[test]
    fn sides_and_targets() {
        let slot = |side, line| Slot { side, stdin: None, blocks: parse(line).unwrap() };
        let slots = [
            slot(0, r##"[{"full_text":"1","separator":false,"instance":"1"},{"full_text":"2","color":3,"bold":true,"instance":"2"}]"##),
            slot(1, r##"[{"full_text":"Sun"}]"##),
            slot(2, r##"[{"full_text":"a","urgent":true}]"##),
            slot(2, r##"[{"full_text":"b","warning":true}]"##),
        ];
        let (line, targets) = draw(&slots, &colors(), 40);
        assert_eq!(
            line,
            "\r\x1b[K\x1b[1G\x1b[0;39;49m 1 \x1b[0;1;38;5;3;49m2 \x1b[m\x1b[18G\x1b[0;39;49m Sun \x1b[m\
             \x1b[34G\x1b[0;1;38;5;15;48;2;255;128;0m a \x1b[0;39;49m|\x1b[0;38;5;0;48;5;3m b \x1b[m"
        );
        let cells: Vec<_> = targets.iter().map(|t| (t.0, t.1, t.2)).collect();
        assert_eq!(cells, [(34, 36, 2), (38, 40, 3), (18, 22, 1), (1, 3, 0), (4, 5, 0)]);
        assert_eq!(targets[4].3["instance"], "2");
        // too narrow to center it: the center ends where the right side starts, or starts where the left side ends
        let cells = |cols| draw(&slots, &colors(), cols).1.iter().map(|t| (t.0, t.1)).collect::<Vec<_>>();
        assert_eq!(cells(17), [(11, 13), (15, 17), (6, 10), (1, 3), (4, 5)]);
        assert_eq!(cells(10)[2], (6, 10));
    }

    #[test]
    fn displays_moved_after_wake() {
        let d = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let office = d(&["DELL U2725QE", "LG SDQHD"]);
        // the bar opened before sleep on the laptop screen, which is gone after waking at the desk
        assert!(displays_moved(&[], &office, "Built-in Retina Display"));
        assert!(!displays_moved(&[], &office, "LG SDQHD"));
        assert!(!displays_moved(&office, &office, "LG SDQHD"));
        assert!(displays_moved(&office, &d(&["DELL U2725QE", "LG SDQHD", "Built-in Retina Display"]), "LG SDQHD"));
        assert!(!displays_moved(&office, &[], "LG SDQHD"));
    }

    #[test]
    fn start_px_covers_the_densest_cell() {
        assert_eq!(start_px(23.0, 16.0, &[2.0, 1.0]), 41.0);
        assert_eq!(start_px(23.0, 16.0, &[2.0, 2.0]), 23.0);
        assert_eq!(start_px(23.0, 16.0, &[]), 23.0);
    }

    #[test]
    fn mouse_presses() {
        let s = "\x1b[<0;13;1M\x1b[<0;13;1m\x1b[<2;20;1M\x1b[<35;29;1M\x1b[<65;5;1M\x1b[<0;7";
        assert_eq!(presses(s), vec![(1, 13), (3, 20), (5, 5)]);
        assert_eq!(presses("x"), vec![]);
    }
}

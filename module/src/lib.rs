//! What a status bar module needs: a program that prints its blocks to stdout and reads its clicks
//! from stdin, in the i3bar protocol (https://i3wm.org/docs/i3bar-protocol.html).
//!
//! Every line on stdout is a JSON array with all of the module's blocks; [] hides it. The bar reads
//! `full_text`, `color`, `background`, `urgent`, `separator`, `name`, `instance` and `markup`, and adds:
//!   color, background  also a palette index (0-255), which follows the kitty theme
//!   warning            true for the bar's warning colours, as `urgent` is for its critical ones
//!   bold               true for bold text
//! A click arrives on stdin as {"name": …, "instance": …, "button": 1}, with the
//! name and instance only if the block has them. KITSTATUS_OUTPUT is the bar's display.

#[cfg(target_os = "macos")]
pub mod cf;
#[cfg(target_os = "macos")]
pub const SPACEMAN: &str = "/Applications/Spaceman.app/Contents/MacOS/spaceman";

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    Palette(u8),
    Rgb(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Ok,
    Warn,
    Crit,
    /// An ok block in its own colour.
    Tint(Color),
}

/// An icon in its idle state.
pub const DIM: Level = Level::Tint(Color::Palette(8));
/// Claude Code's own accent: working agents and a connected Remote Control.
pub const CLAUDE_ORANGE: Level = Level::Tint(Color::Rgb(0xd77757));

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub level: Level,
    pub text: String,
    /// Shares the block before it, without a separator.
    pub joined: bool,
    pub bold: bool,
    /// Comes back in a click on this block.
    pub instance: String,
}

impl Block {
    pub fn new(level: Level, text: impl Into<String>) -> Self {
        Block { level, text: text.into(), joined: false, bold: false, instance: String::new() }
    }

    pub fn joined(self) -> Self {
        Block { joined: true, ..self }
    }
}

/// An icon block and its counts after it, each in its own level; "" and "0" are left out. The icon is critical
/// when a count is, else warning when a count is, else the first count's level, and dimmed without counts.
pub fn counted(icon: impl Into<String>, counts: &[(String, Level)]) -> Vec<Block> {
    let shown: Vec<Block> =
        counts.iter().filter(|c| !matches!(c.0.as_str(), "" | "0")).map(|(n, l)| Block::new(*l, n.clone()).joined()).collect();
    let any = |l| shown.iter().any(|b| b.level == l);
    let level = match shown.first() {
        None => DIM,
        Some(_) if any(Level::Crit) => Level::Crit,
        Some(_) if any(Level::Warn) => Level::Warn,
        Some(b) => b.level,
    };
    [Block::new(level, icon)].into_iter().chain(shown).collect()
}

pub fn level(value: f64, warn: f64, crit: f64) -> Level {
    if value > crit {
        Level::Crit
    } else if value > warn {
        Level::Warn
    } else {
        Level::Ok
    }
}

pub trait Module {
    fn blocks(&mut self) -> Vec<Block>;
    /// A left click on the block with this `instance`.
    fn click(&mut self, _instance: &str) {}
}

struct Pending {
    woken: bool,
    clicks: Vec<String>,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending { woken: false, clicks: Vec::new() });
static CHANGED: Condvar = Condvar::new();

/// Makes `run` read the blocks again now; for a thread that waits on the module's own events.
pub fn wake() {
    PENDING.lock().unwrap().woken = true;
    CHANGED.notify_one();
}

/// Prints the module's blocks when they differ from the last ones, read every `every` and after a click or a wake.
pub fn run(mut module: impl Module, every: Duration) -> ! {
    std::thread::spawn(|| {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Some(instance) = left_click(&line) {
                PENDING.lock().unwrap().clicks.push(instance);
                CHANGED.notify_one();
            }
        }
        std::process::exit(0); // the bar is gone
    });
    let mut shown = None;
    loop {
        let line = line(&module.blocks());
        if shown.as_ref() != Some(&line) {
            if writeln!(io::stdout(), "{line}").is_err() {
                std::process::exit(0);
            }
            shown = Some(line);
        }
        let idle = |p: &mut Pending| !p.woken && p.clicks.is_empty();
        let mut pending = CHANGED.wait_timeout_while(PENDING.lock().unwrap(), every, idle).unwrap().0;
        pending.woken = false;
        let clicks = std::mem::take(&mut pending.clicks);
        drop(pending);
        for instance in &clicks {
            module.click(instance);
        }
        if !clicks.is_empty() {
            std::thread::sleep(Duration::from_millis(300)); // the click's command changes the state first
        }
    }
}

fn line(blocks: &[Block]) -> String {
    let next_joined = blocks.iter().skip(1).map(|b| b.joined).chain([false]);
    let blocks = blocks.iter().zip(next_joined).map(|(b, next_joined)| {
        let mut out = json!({"full_text": b.text});
        match b.level {
            Level::Ok => {}
            Level::Warn => out["warning"] = true.into(),
            Level::Crit => out["urgent"] = true.into(),
            Level::Tint(Color::Palette(n)) => out["color"] = n.into(),
            Level::Tint(Color::Rgb(c)) => out["color"] = format!("#{c:06x}").into(),
        }
        if next_joined {
            out["separator"] = false.into();
        }
        if b.bold {
            out["bold"] = true.into();
        }
        if !b.instance.is_empty() {
            out["instance"] = b.instance.clone().into();
        }
        out
    });
    Value::Array(blocks.collect()).to_string()
}

fn left_click(line: &str) -> Option<String> {
    let click: Value = serde_json::from_str(line.trim_matches([',', '[', ' '])).ok()?;
    (click["button"] == 1).then(|| click["instance"].as_str().unwrap_or_default().to_string())
}

/// The n-th argument from the bar's config; ends the module without it.
pub fn arg(n: usize, name: &str) -> String {
    std::env::args().nth(n).unwrap_or_else(|| {
        eprintln!("missing argument {n}: {name}");
        std::process::exit(2);
    })
}

/// When a slower read inside `blocks` is due.
pub struct Due(Option<Instant>);

impl Due {
    pub fn now() -> Self {
        Due(None)
    }

    pub fn passed(&self) -> bool {
        self.0.is_none_or(|at| Instant::now() > at)
    }

    pub fn after(&mut self, secs: u64) {
        self.0 = Some(Instant::now() + Duration::from_secs(secs));
    }
}

/// Passes each line of a command that prints one per event to `on_line`, on a thread. When the command ends or
/// cannot start, the module ends with 1 and the bar starts it again.
pub fn watch(cmd: &str, args: &[&str], on_line: impl Fn(&str) + Send + 'static) {
    let mut command = Command::new(cmd);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    std::thread::spawn(move || {
        if let Ok(mut child) = command.spawn() {
            for line in BufReader::new(child.stdout.take().expect("piped")).lines().map_while(Result::ok) {
                on_line(&line);
            }
        }
        std::process::exit(1);
    });
}

/// Starts a command in the background, for a click.
pub fn spawn(cmd: &str, args: &[&str]) {
    let child = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    if let Ok(mut child) = child {
        std::thread::spawn(move || child.wait()); // reaps it
    }
}

/// The command's stdout; a command still running after 10 s is killed and is an error.
pub fn output(cmd: &str, args: &[&str]) -> io::Result<String> {
    Ok(exec(cmd, args, "")?.1)
}

/// The exit code (-1 after a signal) and stdout of a command that reads `input` on stdin, with the limit of `output`.
pub fn output_with_stdin(cmd: &str, args: &[&str], input: &str) -> io::Result<(i32, String)> {
    exec(cmd, args, input)
}

fn exec(cmd: &str, args: &[&str], input: &str) -> io::Result<(i32, String)> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(if input.is_empty() { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        // A child that exits before reading all of it is the child's result to report.
        let _ = stdin.write_all(input.as_bytes());
    }
    let mut out = child.stdout.take().expect("piped");
    // Non-blocking, so the pipe is drained while waiting and a full pipe cannot stall the child.
    unsafe { libc::fcntl(out.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut buf = Vec::new();
    loop {
        match out.read_to_end(&mut buf) {
            Ok(_) => break,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e),
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(io::ErrorKind::TimedOut, cmd));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let status = child.wait()?;
    Ok((status.code().unwrap_or(-1), String::from_utf8_lossy(&buf).into_owned()))
}

/// Opens a link in the browser. On Linux a browser started from here would end with the bar, so systemd starts it.
pub fn open(url: &str) {
    if cfg!(target_os = "macos") {
        spawn("open", &[url]);
    } else {
        spawn("systemd-run", &["--user", "--quiet", "xdg-open", url]);
    }
}

/// The command's stdout as JSON; Null when it fails.
pub fn json_output(cmd: &str, args: &[&str]) -> Value {
    output(cmd, args).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// A JSON value as Python's str() shows it: strings without quotes.
pub fn text(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counted_levels() {
        let n = |t: &str, l| (t.to_string(), l);
        let levels = |counts: &[_]| counted('x', counts).iter().map(|b| b.level).collect::<Vec<_>>();
        assert_eq!(counted('x', &[n("0", Level::Warn), n("", Level::Crit)]), vec![Block::new(DIM, "x")]);
        assert_eq!(levels(&[n("1", Level::Warn), n("2", Level::Crit)]), vec![Level::Crit, Level::Warn, Level::Crit]);
        assert_eq!(levels(&[n("0", Level::Crit), n("3", CLAUDE_ORANGE)]), vec![CLAUDE_ORANGE, CLAUDE_ORANGE]);
        assert_eq!(levels(&[n("4", Level::Ok)]), vec![Level::Ok, Level::Ok]);
    }

    #[test]
    fn protocol_lines() {
        let blocks = [
            Block::new(Level::Crit, "a"),
            Block::new(CLAUDE_ORANGE, "1").joined(),
            Block { bold: true, instance: "2".into(), ..Block::new(Level::Warn, "b") },
        ];
        let parsed: Value = serde_json::from_str(&line(&blocks)).unwrap();
        assert_eq!(
            parsed,
            json!([
                {"full_text": "a", "urgent": true, "separator": false},
                {"full_text": "1", "color": "#d77757"},
                {"full_text": "b", "warning": true, "bold": true, "instance": "2"},
            ])
        );
        assert_eq!(left_click(r#"{"instance":"2","button":1}"#), Some("2".into()));
        assert_eq!(left_click(r#",{"button":1}"#), Some("".into()));
        assert_eq!(left_click(r#"{"button":3}"#), None);
        assert_eq!(left_click("["), None);
    }
}

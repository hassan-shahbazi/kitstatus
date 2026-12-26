//! The Spaceman workspaces on this display, the current one in yellow.

use std::ffi::{c_int, CString};
use std::ptr::{null, null_mut};
use std::time::Duration;

use module::{json_output, text, Block, Color, Due, Level, Module, SPACEMAN};
use serde_json::Value;

struct Spaceman {
    output: String,
    displays: Value,
    assigned: Value,
    due: Due,
}

impl Module for Spaceman {
    fn blocks(&mut self) -> Vec<Block> {
        // These two change rarely; a workspace switch only reads the last one.
        if self.due.passed() {
            self.due.after(2);
            self.displays = json_output(SPACEMAN, &["displays"]);
            self.assigned = json_output(SPACEMAN, &["workspaces", "list", "--json"]);
        }
        let debug = json_output(SPACEMAN, &["ctl", "debug"]);
        let Some((all, current)) = on_display(&self.displays, &self.assigned, &debug, &self.output) else {
            return Vec::new(); // Spaceman not running
        };
        all.into_iter()
            .map(|w| match w == current {
                true => Block { bold: true, ..Block::new(Level::Tint(Color::Palette(3)), w).joined() },
                false => Block::new(Level::Ok, w).joined(),
            })
            .collect()
    }
}

/// `output`'s workspaces in config order and its current one. Monitors resolve as Spaceman's
/// docs/configuration.md says: "main", "secondary" (the first non-main display), or a display UUID or
/// name; a missing display falls back to main.
fn on_display(displays: &Value, assigned: &Value, debug: &Value, output: &str) -> Option<(Vec<String>, String)> {
    let displays = displays.as_array()?;
    let id = |d: &Value| d["id"].as_str().map(String::from);
    let this = id(displays.iter().find(|d| d["name"] == output)?);
    let main = displays.iter().find(|d| d["is_main"] == true).and_then(id);
    let secondary = displays.iter().find(|d| d["is_main"] == false).and_then(id).or(main.clone());
    let display = |m: &str| match m {
        "main" => main.clone(),
        "secondary" => secondary.clone(),
        m => displays.iter().find(|d| d["id"] == m || d["name"] == m).and_then(id).or(main.clone()),
    };
    let shown = debug.get("displays")?.as_array()?.iter().find(|d| id(d) == this)?;
    let current = text(shown.get("workspace")?);
    let mut all: Vec<String> = assigned
        .get("workspaces")?
        .as_array()?
        .iter()
        .filter(|w| display(w["monitor"].as_str().unwrap_or_default()) == this)
        .map(|w| text(&w["workspace"]))
        .collect();
    if !all.contains(&current) {
        all.push(current.clone()); // a workspace moved here before config.toml has its new monitor
    }
    Some((all, current))
}

/// Wakes the module on every line Spaceman appends to its journal, one per workspace switch.
fn watch_journal() {
    let home = std::env::var("HOME").unwrap_or_default();
    let path = CString::new(format!("{home}/Library/Application Support/Spaceman/journal.jsonl")).expect("no NUL");
    const ROTATED: u32 = libc::NOTE_DELETE | libc::NOTE_RENAME;
    let kq = unsafe { libc::kqueue() };
    loop {
        let fd = unsafe { libc::open(path.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
        if fd >= 0 {
            let mut ev = libc::kevent {
                ident: fd as usize,
                filter: libc::EVFILT_VNODE,
                flags: libc::EV_ADD | libc::EV_CLEAR,
                fflags: libc::NOTE_WRITE | libc::NOTE_EXTEND | ROTATED,
                data: 0,
                udata: null_mut(),
            };
            unsafe { libc::kevent(kq, &ev, 1, null_mut(), 0, null()) };
            while unsafe { libc::kevent(kq, null(), 0, &mut ev, 1 as c_int, null()) } == 1 {
                module::wake();
                if ev.fflags & ROTATED != 0 {
                    break;
                }
            }
            unsafe { libc::close(fd) };
        } else {
            std::thread::sleep(Duration::from_secs(2)); // Spaceman not started yet
        }
    }
}

fn main() {
    std::thread::spawn(watch_journal);
    let output = std::env::var("KITSTATUS_OUTPUT").unwrap_or_default();
    module::run(Spaceman { output, displays: Value::Null, assigned: Value::Null, due: Due::now() }, Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn workspaces_on_display() {
        // Trimmed from this machine's spaceman displays, workspaces list --json and ctl debug.
        let (dell, lg, builtin) = ("1D6F0C30-E1EE-4177-8005-73AF9A24E385", "D37A0ACE-C27F-4B88-B384-10921714DE26", "37D8832A-2D66-02CA-B9F7-8F30A301B230");
        let displays = json!([
            {"id": dell, "name": "DELL U2725QE", "is_main": true},
            {"id": lg, "name": "LG SDQHD", "is_main": false},
        ]);
        let ws = |n: u8, m: &str| json!({"workspace": n, "monitor": m});
        let mut list = vec![ws(1, dell), ws(2, dell), ws(3, builtin), ws(4, lg), ws(5, lg)];
        list.extend((6..=10).map(|n| ws(n, "secondary")));
        let assigned = json!({"workspaces": list});
        let debug = json!({"active_workspaces": [2, 4], "displays": [{"id": dell, "name": "DELL U2725QE", "workspace": 2}, {"id": lg, "name": "LG SDQHD", "workspace": 4}]});
        let names = |v: &[u8]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(on_display(&displays, &assigned, &debug, "DELL U2725QE"), Some((names(&[1, 2, 3]), "2".into())));
        assert_eq!(on_display(&displays, &assigned, &debug, "LG SDQHD"), Some((names(&[4, 5, 6, 7, 8, 9, 10]), "4".into())));
        assert_eq!(on_display(&displays, &assigned, &debug, "Gone"), None);
        assert_eq!(on_display(&displays, &assigned, &json!(null), "LG SDQHD"), None);
        // secondary falls back to main without a second display; a monitor can be a display name
        let alone = json!([{"id": dell, "name": "DELL U2725QE", "is_main": true}]);
        let assigned = json!({"workspaces": [ws(1, "LG SDQHD"), ws(6, "secondary"), ws(7, "DELL U2725QE")]});
        let debug = json!({"displays": [{"id": dell, "workspace": 9}]});
        assert_eq!(on_display(&alone, &assigned, &debug, "DELL U2725QE"), Some((names(&[1, 6, 7, 9]), "9".into())));
    }
}

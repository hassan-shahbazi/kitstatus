//! How many kitcrew master agents are working or blocked: agents <kitten>. A click brings the main kitty forward.

use std::time::Duration;

use module::{counted, Block, Level, Module, CLAUDE_ORANGE};

const AGENTS: char = '\u{ec82}'; // nf-cod claude, new in Nerd Fonts 3.5
// The main kitty's listen_on, unix:/tmp/kitty-remote-control; kitty appends its pid, and a crashed one leaves its
// socket. open -a would make kitty open a new window when Spaceman has its windows on another workspace.
const FOCUS_KITTY: &str =
    "for s in /tmp/kitty-remote-control-*; do \"$0\" @ --to \"unix:$s\" focus-window && break; done";

struct Agents {
    kitten: String,
    /// "<working> <blocked> <kitty pid>\n", which kitcrew's Kitty watcher rewrites in place on every change.
    path: String,
    masters: (usize, usize),
}

/// The (working, blocked) master counts; none without a running Kitty, None while the file is half written.
fn counts(line: &str, alive: impl Fn(i32) -> bool) -> Option<(usize, usize)> {
    let mut n = line.strip_suffix('\n')?.split(' ');
    let masters = (n.next()?.parse().ok()?, n.next()?.parse().ok()?);
    Some(if alive(n.next()?.parse().ok()?) { masters } else { (0, 0) })
}

impl Module for Agents {
    fn blocks(&mut self) -> Vec<Block> {
        let line = std::fs::read_to_string(&self.path).unwrap_or("0 0 0\n".into());
        self.masters = counts(&line, |pid| unsafe { libc::kill(pid, 0) == 0 }).unwrap_or(self.masters);
        // idle or done masters look like no masters: a dimmed icon only
        let (working, blocked) = self.masters;
        counted(AGENTS, &[(working.to_string(), CLAUDE_ORANGE), (blocked.to_string(), Level::Crit)])
    }

    fn click(&mut self, _: &str) {
        module::spawn("/bin/sh", &["-c", FOCUS_KITTY, &self.kitten]);
    }
}

fn main() {
    let path = format!("{}/.cache/kitcrew/masters", std::env::var("HOME").unwrap_or_default());
    module::run(Agents { kitten: module::arg(1, "kitten path"), path, masters: (0, 0) }, Duration::from_secs(1));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masters_counts() {
        assert_eq!(counts("2 1 1014\n", |_| true), Some((2, 1)));
        assert_eq!(counts("2 1 1014\n", |_| false), Some((0, 0))); // Kitty crashed
        assert_eq!(counts("", |_| true), None);
        assert_eq!(counts("2 1 10", |_| true), None);
    }
}

//! Claude Code Remote Control's state: remote-control <command>, whose `status` prints on, connecting, failed or off.
//! A click runs its `toggle`.

use std::time::Duration;

use module::{Block, Level, Module, CLAUDE_ORANGE, DIM};

const REMOTE: char = '\u{f0454}'; // nf-md remote

struct RemoteControl(String);

impl Module for RemoteControl {
    fn blocks(&mut self) -> Vec<Block> {
        let level = match module::output(&self.0, &["status"]).as_deref().map(str::trim) {
            Ok("on") => CLAUDE_ORANGE,
            Ok("connecting") => Level::Warn,
            Ok("failed") => Level::Crit,
            _ => DIM,
        };
        vec![Block::new(level, REMOTE)]
    }

    fn click(&mut self, _: &str) {
        module::spawn(&self.0, &["toggle"]);
    }
}

fn main() {
    module::run(RemoteControl(module::arg(1, "command")), Duration::from_secs(2));
}

//! The first line a shell command prints: command <seconds> <shell command> [click command]. A click runs the
//! click command.

use std::time::Duration;

use module::{Block, Level, Module};

struct Command {
    command: String,
    click: Option<String>,
}

impl Module for Command {
    fn blocks(&mut self) -> Vec<Block> {
        let out = module::output("sh", &["-c", &self.command]).unwrap_or_default();
        out.lines().next().filter(|l| !l.is_empty()).map(|l| Block::new(Level::Ok, l)).into_iter().collect()
    }

    fn click(&mut self, _: &str) {
        if let Some(click) = &self.click {
            module::spawn("sh", &["-c", click]);
        }
    }
}

fn main() {
    let seconds = module::arg(1, "seconds").parse().expect("seconds is a number");
    let command = Command { command: module::arg(2, "shell command"), click: std::env::args().nth(3) };
    module::run(command, Duration::from_secs(seconds));
}

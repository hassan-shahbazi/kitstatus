//! An icon that is green while a shell command succeeds and red while it fails: check <seconds> <icon> <shell command>.

use std::time::Duration;

use module::{Block, Color, Level, Module};

const GREEN: Level = Level::Tint(Color::Palette(2));

struct Check {
    icon: String,
    command: String,
}

impl Module for Check {
    fn blocks(&mut self) -> Vec<Block> {
        let out = module::output("sh", &["-c", &format!("({}\n) > /dev/null && echo ok", self.command)]);
        let level = if out.is_ok_and(|o| o == "ok\n") { GREEN } else { Level::Crit };
        vec![Block::new(level, &*self.icon)]
    }
}

fn main() {
    let seconds = module::arg(1, "seconds").parse().expect("seconds is a number");
    module::run(Check { icon: module::arg(2, "icon"), command: module::arg(3, "shell command") }, Duration::from_secs(seconds));
}

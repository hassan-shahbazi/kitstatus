//! The internal battery's percent, and whether it is charging.

use module::{level, Block, Level, Module};

const BATTERY: char = '\u{f0079}';
const CHARGING: char = '\u{f0084}';

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

struct Battery;

impl Module for Battery {
    fn blocks(&mut self) -> Vec<Block> {
        let block = platform::power().map(|(pct, on_battery)| match on_battery {
            true => Block::new(level(100.0 - pct as f64, 50.0, 85.0), format!("{BATTERY} {pct}%")),
            false => Block::new(Level::Ok, format!("{CHARGING} {pct}%")),
        });
        block.into_iter().collect()
    }
}

fn main() {
    module::run(Battery, platform::EVERY);
}

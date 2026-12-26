//! Memory in use: on macOS the active, wired and compressed pages, on Linux what MemAvailable leaves.

use std::time::Duration;

use module::{level, Block, Module};

const MEM: char = '\u{f035b}'; // nf-md memory

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

struct Memory(platform::Source);

impl Module for Memory {
    fn blocks(&mut self) -> Vec<Block> {
        let Some(mem) = self.0.percent() else { return Vec::new() };
        vec![Block::new(level(mem as f64, 65.0, 90.0), format!("{MEM} {mem}%"))]
    }
}

fn main() {
    module::run(Memory(platform::Source::new()), Duration::from_secs(2));
}

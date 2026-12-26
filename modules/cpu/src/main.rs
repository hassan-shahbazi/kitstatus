//! CPU use since the previous update.

use std::time::Duration;

use module::{level, Block, Module};

const CPU: char = '\u{f0ee0}'; // nf-md cpu_64_bit

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

struct Cpu {
    source: platform::Source,
    ticks: (i64, i64), // (busy, total) at the previous update
}

impl Module for Cpu {
    fn blocks(&mut self) -> Vec<Block> {
        let Some((busy, total)) = self.source.ticks() else { return Vec::new() };
        let cpu = if total > self.ticks.1 { ((busy - self.ticks.0) * 100).div_euclid(total - self.ticks.1) } else { 0 };
        self.ticks = (busy, total);
        vec![Block::new(level(cpu as f64, 65.0, 90.0), format!("{CPU} {cpu}%"))]
    }
}

fn main() {
    module::run(Cpu { source: platform::Source::new(), ticks: (0, 0) }, Duration::from_secs(2));
}

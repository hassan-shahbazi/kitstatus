//! The GPU's busy percent: on macOS the first IOAccelerator's, on Linux an NVIDIA GPU's with its memory.

use std::time::Duration;

use module::{Block, Module};

const GPU: char = '\u{f08ae}'; // nf-md expansion_card

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

struct Gpu(platform::Source);

impl Module for Gpu {
    fn blocks(&mut self) -> Vec<Block> {
        self.0.block().into_iter().collect()
    }
}

fn main() {
    module::run(Gpu(platform::Source::new()), Duration::from_secs(if cfg!(target_os = "macos") { 2 } else { 5 }));
}

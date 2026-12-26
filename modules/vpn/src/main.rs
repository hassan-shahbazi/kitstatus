//! Whether a VPN is connected, and its gateway: the icon and the gateway's name, or the dimmed icon alone.

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

use module::{Block, Level, DIM};

const ON: char = '\u{f0565}'; // nf-md shield_check
const OFF: char = '\u{f099e}'; // nf-md shield_off

/// The gateway is None while disconnected, and "" when it has no name.
fn vpn_blocks(gateway: Option<String>) -> Vec<Block> {
    match gateway {
        None => vec![Block::new(DIM, OFF)],
        Some(name) if name.is_empty() => vec![Block::new(Level::Ok, ON)],
        Some(name) => vec![Block::new(Level::Ok, ON), Block::new(Level::Ok, name).joined()],
    }
}

fn main() {
    platform::main();
}

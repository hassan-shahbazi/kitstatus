//! The keyboard layout as a short text. A click selects the next layout.

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

fn main() {
    platform::main();
}

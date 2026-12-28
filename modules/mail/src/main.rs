//! The unread mails of an inbox. A click opens the mail client on macOS and runs a shell command on Linux.

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

fn main() {
    platform::main();
}

//! Whether the display may sleep and lock. A click keeps it awake, or lets it sleep again.

use std::ffi::c_int;
use std::ptr::null;
use std::time::Duration;

use module::cf::{cfstr, int, CFDictionaryGetValue, CFRef, CFRelease};
use module::{Block, Level, Module};

const LOCKED: char = '\u{f033e}'; // nf-md lock
const UNLOCKED: char = '\u{f0fc6}'; // nf-md lock_open_variant (lock_open looks closed at this size)

const TOGGLE: &str = "launchctl list local.caffeinate-display >/dev/null 2>&1 \
    && launchctl remove local.caffeinate-display \
    || launchctl submit -l local.caffeinate-display -- /usr/bin/caffeinate -d";

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPMCopyAssertionsStatus(status: *mut CFRef) -> c_int;
}

struct DisplayLock(CFRef);

impl Module for DisplayLock {
    /// The lock opens while any app, such as "caffeinate -d", keeps the display from sleeping.
    fn blocks(&mut self) -> Vec<Block> {
        let mut status: CFRef = null();
        if unsafe { IOPMCopyAssertionsStatus(&mut status) } != 0 {
            return Vec::new();
        }
        let count = unsafe { int(CFDictionaryGetValue(status, self.0)) }.unwrap_or(0);
        unsafe { CFRelease(status) };
        vec![Block::new(Level::Ok, if count > 0 { UNLOCKED } else { LOCKED })]
    }

    fn click(&mut self, _: &str) {
        module::spawn("/bin/sh", &["-c", TOGGLE]);
    }
}

fn main() {
    module::run(DisplayLock(cfstr("PreventUserIdleDisplaySleep")), Duration::from_secs(2));
}

//! The displays on macOS: their scales, and when a panel per display must open again.

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use module::cf::{cfstr, CFBooleanGetValue, CFDictionaryGetValue, CFRef, CFRelease};

use crate::{displays_moved, Event};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayCopyDisplayMode(display: u32) -> CFRef;
    fn CGDisplayModeGetHeight(mode: CFRef) -> usize;
    fn CGDisplayModeGetPixelHeight(mode: CFRef) -> usize;
    fn CGDisplayModeRelease(mode: CFRef);
    fn CGDisplayRegisterReconfigurationCallback(cb: extern "C" fn(u32, u32, *mut c_void), user: *mut c_void) -> i32;
    fn CGSessionCopyCurrentDictionary() -> CFRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRunLoopRun();
}

/// Backing pixels per point of each active display.
pub fn scales() -> Vec<f64> {
    let mut ids = [0u32; 32];
    let mut n = 0;
    unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut n) };
    let scale = |id: u32| unsafe {
        let mode = CGDisplayCopyDisplayMode(id);
        if mode.is_null() {
            return None;
        }
        let s = CGDisplayModeGetPixelHeight(mode) as f64 / CGDisplayModeGetHeight(mode) as f64;
        CGDisplayModeRelease(mode);
        Some(s)
    };
    ids[..n as usize].iter().filter_map(|&id| scale(id)).collect()
}

/// Set when the displays changed; every panel then ends together, with the screen unlocked.
static LEAVING: AtomicBool = AtomicBool::new(false);

/// Marks the bar to end when a display is added or removed (a lid opened or closed, a monitor plugged in).
extern "C" fn displays_changed(_display: u32, flags: u32, _user: *mut c_void) {
    const ADD: u32 = 1 << 4; // kCGDisplayAddFlag
    const REMOVE: u32 = 1 << 5; // kCGDisplayRemoveFlag
    if flags & (ADD | REMOVE) != 0 {
        LEAVING.store(true, Ordering::Relaxed);
    }
}

/// Whether the lock screen is up. kitty panels opened under it stay hidden after the unlock.
fn screen_locked() -> bool {
    unsafe {
        let session = CGSessionCopyCurrentDictionary();
        if session.is_null() {
            return false;
        }
        let key = cfstr("CGSSessionScreenIsLocked");
        let v = CFDictionaryGetValue(session, key);
        let locked = !v.is_null() && CFBooleanGetValue(v) != 0;
        CFRelease(key);
        CFRelease(session);
        locked
    }
}

/// The display names Spaceman sees; none while it is not running.
fn displays() -> Vec<String> {
    let displays = module::json_output(module::SPACEMAN, &["displays"]);
    displays.as_array().into_iter().flatten().filter_map(|d| d["name"].as_str().map(String::from)).collect()
}

pub fn watch_displays(display: String, tx: Sender<Event>) {
    // The callback runs on the run loop of the thread that registers it.
    std::thread::spawn(|| unsafe {
        CGDisplayRegisterReconfigurationCallback(displays_changed, null_mut());
        CFRunLoopRun();
    });
    std::thread::spawn(move || {
        let mut old = Vec::new();
        loop {
            // A wake can change displays without displays_changed seeing an add or remove.
            let now = displays();
            if displays_moved(&old, &now, &display) {
                LEAVING.store(true, Ordering::Relaxed);
            }
            if LEAVING.load(Ordering::Relaxed) && !screen_locked() {
                let _ = tx.send(Event::DisplaysChanged);
            }
            if !now.is_empty() {
                old = now;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

//! The keyboard layout's main language, such as "fi". A click selects the next enabled layout.

use std::ffi::c_int;
use std::ptr::null;
use std::time::Duration;

use module::cf::{items, string, CFBooleanGetValue, CFEqual, CFRef, CFRelease};
use module::{Block, Level, Module};

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRunLoopRunInMode(mode: CFRef, seconds: f64, return_after_source: u8) -> i32;
    static kCFRunLoopDefaultMode: CFRef;
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn TISCopyCurrentKeyboardInputSource() -> CFRef;
    fn TISGetInputSourceProperty(source: CFRef, key: CFRef) -> CFRef;
    fn TISCreateInputSourceList(properties: CFRef, include_all_installed: u8) -> CFRef;
    fn TISSelectInputSource(source: CFRef) -> c_int;
    static kTISPropertyInputSourceLanguages: CFRef;
    static kTISPropertyInputSourceID: CFRef;
    static kTISPropertyInputSourceCategory: CFRef;
    static kTISPropertyInputSourceIsSelectCapable: CFRef;
    static kTISCategoryKeyboardInputSource: CFRef;
}

struct Keyboard;

impl Module for Keyboard {
    fn blocks(&mut self) -> Vec<Block> {
        let lang = unsafe {
            // The layout is cached until its change notification is handled on this thread's run loop.
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.0, 0);
            let source = TISCopyCurrentKeyboardInputSource();
            if source.is_null() {
                return Vec::new();
            }
            let langs = items(TISGetInputSourceProperty(source, kTISPropertyInputSourceLanguages)); // owned by source
            let lang = langs.first().map_or_else(String::new, |&l| string(l));
            CFRelease(source);
            lang
        };
        if lang.is_empty() { Vec::new() } else { vec![Block::new(Level::Ok, lang.to_lowercase())] }
    }

    /// The enabled layouts in the order the input menu lists them.
    fn click(&mut self, _: &str) {
        unsafe {
            let all = TISCreateInputSourceList(null(), 0);
            if all.is_null() {
                return;
            }
            let mut layouts = items(all);
            layouts.retain(|&s| {
                let selectable = TISGetInputSourceProperty(s, kTISPropertyInputSourceIsSelectCapable);
                let category = TISGetInputSourceProperty(s, kTISPropertyInputSourceCategory);
                !selectable.is_null()
                    && CFBooleanGetValue(selectable) != 0
                    && !category.is_null()
                    && CFEqual(category, kTISCategoryKeyboardInputSource) != 0
            });
            let current = TISCopyCurrentKeyboardInputSource();
            let id = |s| TISGetInputSourceProperty(s, kTISPropertyInputSourceID);
            let at = (!current.is_null()).then(|| layouts.iter().position(|&s| CFEqual(id(s), id(current)) != 0)).flatten();
            if let Some(&next) = layouts.get(at.map_or(0, |i| (i + 1) % layouts.len())) {
                TISSelectInputSource(next);
            }
            if !current.is_null() {
                CFRelease(current);
            }
            CFRelease(all);
        }
    }
}

pub fn main() {
    module::run(Keyboard, Duration::from_secs(2));
}

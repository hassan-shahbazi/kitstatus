//! The first IOAccelerator's PerformanceStatistics.

use std::ffi::{c_char, c_int};
use std::ptr::null;

use module::cf::{cfstr, int, CFDictionaryGetValue, CFRef, CFRelease};
use module::{level, Block};

use crate::GPU;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFRef;
    fn IOServiceGetMatchingServices(main_port: u32, matching: CFRef, iter: *mut u32) -> c_int;
    fn IOIteratorNext(iter: u32) -> u32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: CFRef, alloc: CFRef, options: u32) -> CFRef;
    fn IOObjectRelease(obj: u32) -> c_int;
}

/// None without a GPU that reports its use.
fn gpu() -> Option<u64> {
    unsafe {
        let mut iter = 0;
        // Consumes the matching dictionary; 0 is kIOMainPortDefault.
        if IOServiceGetMatchingServices(0, IOServiceMatching(c"IOAccelerator".as_ptr()), &mut iter) != 0 {
            return None;
        }
        let keys = ["PerformanceStatistics", "Device Utilization %"].map(cfstr);
        let mut found = None;
        while found.is_none() {
            let entry = IOIteratorNext(iter);
            if entry == 0 {
                break;
            }
            let stats = IORegistryEntryCreateCFProperty(entry, keys[0], null(), 0);
            IOObjectRelease(entry);
            if stats.is_null() {
                continue;
            }
            found = int(CFDictionaryGetValue(stats, keys[1])).map(|n| n.clamp(0, 100) as u64);
            CFRelease(stats);
        }
        IOObjectRelease(iter);
        for k in keys {
            CFRelease(k);
        }
        found
    }
}

pub struct Source;

impl Source {
    pub fn new() -> Self {
        Source
    }

    pub fn block(&self) -> Option<Block> {
        gpu().map(|g| Block::new(level(g as f64, 65.0, 90.0), format!("{GPU} {g}%")))
    }
}

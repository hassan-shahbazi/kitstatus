//! CoreFoundation helpers for the macOS modules.

use std::ffi::{c_char, c_int, c_void, CString};
use std::ptr::null;

pub type CFRef = *const c_void;
const UTF8: u32 = 0x0800_0100;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(alloc: CFRef, s: *const c_char, encoding: u32) -> CFRef;
    fn CFStringGetCString(s: CFRef, buf: *mut c_char, size: isize, encoding: u32) -> u8;
    fn CFNumberGetValue(number: CFRef, kind: isize, value: *mut c_void) -> u8;
    fn CFArrayGetCount(array: CFRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CFRef, index: isize) -> CFRef;
    pub fn CFDictionaryGetValue(dict: CFRef, key: CFRef) -> CFRef;
    pub fn CFBooleanGetValue(b: CFRef) -> u8;
    pub fn CFEqual(a: CFRef, b: CFRef) -> u8;
    pub fn CFRelease(cf: CFRef);
}

/// A new CFString; the caller releases it.
pub fn cfstr(s: &str) -> CFRef {
    let s = CString::new(s).expect("no NUL");
    unsafe { CFStringCreateWithCString(null(), s.as_ptr(), UTF8) }
}

/// A CFString as a String; empty for null.
///
/// # Safety
/// `cf` is null or a live CFString.
pub unsafe fn string(cf: CFRef) -> String {
    let mut buf = [0u8; 256];
    if cf.is_null() || CFStringGetCString(cf, buf.as_mut_ptr().cast(), buf.len() as isize, UTF8) == 0 {
        return String::new();
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(0);
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// A CFNumber as an int; None for null.
///
/// # Safety
/// `cf` is null or a live CFNumber.
pub unsafe fn int(cf: CFRef) -> Option<c_int> {
    let mut n: c_int = 0;
    (!cf.is_null() && CFNumberGetValue(cf, 9, (&mut n as *mut c_int).cast()) != 0).then_some(n) // kCFNumberIntType
}

/// The items of a CFArray, still owned by it; none for null.
///
/// # Safety
/// `array` is null or a live CFArray.
pub unsafe fn items(array: CFRef) -> Vec<CFRef> {
    let n = if array.is_null() { 0 } else { CFArrayGetCount(array) };
    (0..n).map(|i| CFArrayGetValueAtIndex(array, i)).collect()
}

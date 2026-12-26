//! host_statistics' CPU load.

use std::ffi::c_int;

const HOST_CPU_LOAD_INFO: c_int = 3;

extern "C" {
    fn mach_host_self() -> u32;
    fn host_statistics(host: u32, flavor: c_int, info: *mut c_int, count: *mut u32) -> c_int;
}

pub struct Source(u32);

impl Source {
    pub fn new() -> Self {
        Source(unsafe { mach_host_self() })
    }

    /// (busy, total) ticks since boot.
    pub fn ticks(&self) -> Option<(i64, i64)> {
        let mut t = [0u32; 4]; // user, system, idle and nice
        let mut count = 4;
        if unsafe { host_statistics(self.0, HOST_CPU_LOAD_INFO, t.as_mut_ptr().cast(), &mut count) } != 0 {
            return None;
        }
        Some((t[0] as i64 + t[1] as i64 + t[3] as i64, t.iter().map(|&x| x as i64).sum::<i64>()))
    }
}

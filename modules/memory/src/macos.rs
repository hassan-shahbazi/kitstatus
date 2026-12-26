//! host_statistics64's active, wired and compressed pages.

use std::ffi::c_int;

const HOST_VM_INFO64: c_int = 4;

extern "C" {
    fn mach_host_self() -> u32;
    fn host_statistics64(host: u32, flavor: c_int, info: *mut c_int, count: *mut u32) -> c_int;
}

/// vm_statistics64 from <mach/vm_statistics.h>.
#[repr(C)]
#[derive(Default)]
struct VmStatistics64 {
    free: u32,
    active: u32,
    inactive: u32,
    wire: u32,
    counters: [u64; 9], // zero_fill .. purges
    purgeable: u32,
    speculative: u32,
    swap_counters: [u64; 4], // decompressions .. swapouts
    compressor: u32,
    throttled: u32,
    external: u32,
    internal: u32,
    total_uncompressed_pages_in_compressor: u64,
}

pub struct Source {
    host: u32,
    pages: u64,
}

impl Source {
    pub fn new() -> Self {
        let (host, pages) = unsafe { (mach_host_self(), libc::sysconf(libc::_SC_PHYS_PAGES) as u64) };
        Source { host, pages }
    }

    pub fn percent(&self) -> Option<u64> {
        let mut vm = VmStatistics64::default();
        let mut count = (std::mem::size_of::<VmStatistics64>() / 4) as u32;
        if unsafe { host_statistics64(self.host, HOST_VM_INFO64, (&mut vm as *mut VmStatistics64).cast(), &mut count) } != 0 {
            return None;
        }
        Some((vm.active as u64 + vm.wire as u64 + vm.compressor as u64) * 100 / self.pages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vm_statistics_layout() {
        assert_eq!(std::mem::size_of::<VmStatistics64>(), 152); // HOST_VM_INFO64_COUNT 38
    }
}

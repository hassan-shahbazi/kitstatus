//! /proc/meminfo.

use std::fs;

pub struct Source;

impl Source {
    pub fn new() -> Self {
        Source
    }

    pub fn percent(&self) -> Option<u64> {
        used_percent(&fs::read_to_string("/proc/meminfo").ok()?)
    }
}

/// The share of MemTotal that MemAvailable leaves in use.
fn used_percent(meminfo: &str) -> Option<u64> {
    let kb = |key: &str| meminfo.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok());
    let total = kb("MemTotal")?;
    (total.checked_sub(kb("MemAvailable")?)? * 100).checked_div(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_is_total_minus_available() {
        let meminfo = "MemTotal:       32768000 kB\nMemFree:         1024000 kB\nMemAvailable:   24576000 kB\nBuffers:          204800 kB\n";
        assert_eq!(used_percent(meminfo), Some(25));
        assert_eq!(used_percent("MemTotal: 1 kB\n"), None);
    }
}

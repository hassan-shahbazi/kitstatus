//! The used share of a volume: disk <path>. On btrfs the metadata's fill follows it.

use std::ffi::CString;
use std::fs;
use std::time::Duration;

use module::{level, Block, Module};

const DISK: char = '\u{f02ca}'; // nf-md harddisk

struct Disk {
    path: CString,
    uuid: Option<String>, // of the btrfs filesystem
}

impl Disk {
    fn metadata(&self) -> Option<u64> {
        let read = |f: &str| fs::read_to_string(format!("/sys/fs/btrfs/{}/allocation/metadata/{f}", self.uuid.as_ref()?)).ok()?.trim().parse::<u64>().ok();
        (read("bytes_used")? * 100).checked_div(read("total_bytes")?)
    }
}

impl Module for Disk {
    fn blocks(&mut self) -> Vec<Block> {
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(self.path.as_ptr(), &mut st) } != 0 || st.f_blocks == 0 {
            return Vec::new();
        }
        let disk = (st.f_blocks as u64 - st.f_bavail as u64) * 100 / st.f_blocks as u64;
        // Metadata that cannot grow gives "No space left" while df still shows free space.
        vec![match self.metadata() {
            Some(meta) => Block::new(level(disk.max(meta) as f64, 70.0, 85.0), format!("{DISK} {disk}% ({meta}%)")),
            None => Block::new(level(disk as f64, 65.0, 90.0), format!("{DISK} {disk}%")),
        }]
    }
}

fn main() {
    let path = module::arg(1, "path");
    let uuid = module::output("findmnt", &["-no", "UUID", &path]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    module::run(Disk { path: CString::new(path).expect("no NUL"), uuid }, Duration::from_secs(5));
}

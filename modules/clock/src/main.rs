//! The local time: clock <strftime format>, in LC_TIME's language. A click opens today's month in Calendar on macOS.

use std::ffi::{c_char, CString};
use std::ptr::null_mut;
use std::time::Duration;

use module::{Block, Level, Module};

extern "C" {
    fn strftime(s: *mut c_char, max: usize, format: *const c_char, tm: *const libc::tm) -> usize;
}

struct Clock(CString);

impl Module for Clock {
    fn blocks(&mut self) -> Vec<Block> {
        let mut buf = [0u8; 256];
        let n = unsafe {
            let now = libc::time(null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&now, &mut tm);
            strftime(buf.as_mut_ptr().cast(), buf.len(), self.0.as_ptr(), &tm)
        };
        vec![Block::new(Level::Ok, String::from_utf8_lossy(&buf[..n]))]
    }

    #[cfg(target_os = "macos")]
    fn click(&mut self, _: &str) {
        // Calendar has no URL for a view; its AppleScript switches to the month around today.
        const MONTH_VIEW: &str = "tell application \"Calendar\"
    switch view to month view
    view calendar at (current date)
end tell";
        module::spawn("/bin/sh", &["-c", "open -a Calendar && osascript -e \"$0\"", MONTH_VIEW]);
    }
}

fn main() {
    let format = CString::new(module::arg(1, "strftime format")).expect("no NUL");
    unsafe { libc::setlocale(libc::LC_TIME, c"".as_ptr()) };
    module::run(Clock(format), Duration::from_secs(1));
}

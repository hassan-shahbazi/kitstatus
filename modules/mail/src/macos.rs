//! Mail's unread count, hidden while Mail is not running. A click opens Mail.

use std::time::Duration;

use module::{counted, Block, Level, Module};

const MAIL: char = '\u{f0e0}'; // nf-fa envelope
// The unified inbox, without starting Mail when it is not running.
const UNREAD: &str = "if application \"Mail\" is running then tell application \"Mail\" to get unread count of inbox";

struct Mail;

impl Module for Mail {
    fn blocks(&mut self) -> Vec<Block> {
        let unread = module::output("osascript", &["-e", UNREAD]).ok().and_then(|s| s.trim().parse::<u64>().ok());
        unread.map(|n| counted(MAIL, &[(n.to_string(), Level::Warn)])).unwrap_or_default()
    }

    fn click(&mut self, _: &str) {
        module::spawn("open", &["-a", "Mail"]);
    }
}

pub fn main() {
    module::run(Mail, Duration::from_secs(60));
}

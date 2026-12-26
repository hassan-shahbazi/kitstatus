//! Slack's Dock badge, hidden while Slack is not running. A click opens Slack.

use std::time::Duration;

use module::{counted, Block, Level, Module};

const SLACK: char = '\u{f198}'; // nf-fa slack

/// The label of lsappinfo's "StatusLabel"={ "label"="3" } line: the unread count, "•" for unread channels
/// without a mention, or ""; None without the line, as for a Slack that is not running.
fn badge(info: &str) -> Option<&str> {
    const KEY: &str = "\"StatusLabel\"={ \"label\"=\"";
    let rest = &info[info.find(KEY)? + KEY.len()..];
    Some(&rest[..rest.find('"')?])
}

struct Slack;

impl Module for Slack {
    fn blocks(&mut self) -> Vec<Block> {
        let info = module::output("lsappinfo", &["info", "-long", "-app", "com.tinyspeck.slackmacgap"]).unwrap_or_default();
        badge(&info).map(|label| counted(SLACK, &[(label.to_string(), Level::Warn)])).unwrap_or_default()
    }

    fn click(&mut self, _: &str) {
        module::spawn("open", &["-a", "Slack"]);
    }
}

fn main() {
    module::run(Slack, Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_parse() {
        assert_eq!(badge("    \"StatusLabel\"={ \"label\"=\"12\" }\n"), Some("12"));
        assert_eq!(badge("\"StatusLabel\"={ \"label\"=\"\" }"), Some(""));
        assert_eq!(badge("bundleID=[ NULL ]"), None);
    }
}

//! The unread mails of an IMAP inbox: mail URL USER COMMAND [CLICK]. COMMAND is a program, without arguments, that
//! prints the password; it runs on every read and nothing is stored. A click runs the shell command CLICK.

use std::time::Duration;

use module::{counted, Block, Due, Level, Module, DIM};

const MAIL: char = '\u{f0e0}'; // nf-fa envelope

struct Mail {
    url: String,
    user: String,
    password_command: String,
    click: Option<String>,
    unread: Option<u64>,
    due: Due,
}

impl Module for Mail {
    fn blocks(&mut self) -> Vec<Block> {
        if self.due.passed() {
            self.due.after(60);
            // An empty password means there is none, so curl is not started.
            let password = module::output(&self.password_command, &[]).unwrap_or_default();
            let password = password.trim();
            self.unread = None;
            if !password.is_empty() {
                let config = curl_config(&self.url, &self.user, password);
                let args = ["--silent", "--max-time", "9", "--config", "-"];
                if let Ok((code, out)) = module::output_with_stdin("curl", &args, &config) {
                    match code {
                        0 => self.unread = unseen(&out),
                        // Repeated wrong logins can lock the account.
                        67 => self.due.after(1800),
                        _ => {}
                    }
                }
            }
        }
        match self.unread {
            Some(n) => counted(MAIL, &[(n.to_string(), Level::Warn)]),
            // A failed read must not look like an empty inbox.
            None => vec![Block::new(DIM, MAIL), Block::new(DIM, "?").joined()],
        }
    }

    fn click(&mut self, _: &str) {
        if let Some(click) = &self.click {
            module::spawn("sh", &["-c", click]);
        }
    }
}

/// A curl config; the password goes in through stdin, as arguments show in `ps`.
fn curl_config(url: &str, user: &str, password: &str) -> String {
    let quoted = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t");
    format!("url = \"{}\"\nuser = \"{}\"\nrequest = \"STATUS INBOX (UNSEEN)\"\n", quoted(url), quoted(&format!("{user}:{password}")))
}

/// The count in a line such as `* STATUS "INBOX" (UNSEEN 5)`.
fn unseen(reply: &str) -> Option<u64> {
    let rest = reply.lines().find(|l| l.starts_with("* STATUS"))?.split("UNSEEN ").nth(1)?;
    rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

pub fn main() {
    let mail = Mail {
        url: module::arg(1, "url"),
        user: module::arg(2, "user"),
        password_command: module::arg(3, "password command"),
        click: std::env::args().nth(4),
        unread: None,
        due: Due::now(),
    };
    module::run(mail, Duration::from_secs(60));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_reply() {
        assert_eq!(unseen("* STATUS \"INBOX\" (UNSEEN 5)\r\n"), Some(5));
        assert_eq!(unseen("* STATUS INBOX (UNSEEN 0)\r\n"), Some(0));
        assert_eq!(unseen("* 3 EXISTS\r\n* STATUS \"INBOX\" (UNSEEN 12)\r\n"), Some(12));
        assert_eq!(unseen("* STATUS \"INBOX\" (MESSAGES 9)\r\n"), None);
        assert_eq!(unseen(""), None);
    }

    #[test]
    fn config_escapes() {
        let config = curl_config("imaps://h", "me@x", "a\"b\\c\nd");
        assert_eq!(config, "url = \"imaps://h\"\nuser = \"me@x:a\\\"b\\\\c\\nd\"\nrequest = \"STATUS INBOX (UNSEEN)\"\n");
    }
}

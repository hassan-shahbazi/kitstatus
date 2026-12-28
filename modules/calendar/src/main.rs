//! How many timed events are left today, coloured by the time to the next one. A click opens that event.

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

use std::io::ErrorKind;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use module::{counted, level, Block, Due, Level, Module, DIM};

const CALENDAR: char = '\u{f073}'; // nf-fa calendar

/// (start, what the platform opens it with: EventKit id on macOS, a link or "" on Linux)
type Event = (f64, String);

/// The events by start time.
fn parse(out: &str) -> Vec<Event> {
    let mut events: Vec<Event> =
        out.lines().filter_map(|l| l.split_once('\t')).filter_map(|(start, id)| Some((start.parse().ok()?, id.to_string()))).collect();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    events
}

/// The count of events left after now, and its level from the next one's start, from 2 hours before it.
fn next_event(events: &[Event], now: f64) -> (Level, usize) {
    let left: Vec<_> = events.iter().filter(|e| e.0 > now).collect();
    let mins = left.first().map_or(f64::MAX, |next| (next.0 - now) / 60.0);
    (if mins > 120.0 { Level::Ok } else { level(-mins, -45.0, -10.0) }, left.len())
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

struct Calendar {
    source: platform::Source,
    events: Vec<Event>,
    read: bool,
    due: Due,
}

impl Module for Calendar {
    fn blocks(&mut self) -> Vec<Block> {
        // The minutes left are counted on every update; the calendar itself is read every 10 minutes.
        if self.due.passed() {
            self.due.after(600);
            match self.source.events() {
                Ok(events) => (self.events, self.read) = (events, true),
                // Repeated wrong logins can lock the account.
                Err(e) if e.kind() == ErrorKind::PermissionDenied => self.due.after(1800),
                Err(_) => self.due.after(60),
            }
        }
        // Without a first read, a count of 0 would look like an empty day.
        if !self.read && cfg!(not(target_os = "macos")) {
            return vec![Block::new(DIM, CALENDAR), Block::new(DIM, "?").joined()];
        }
        let (level, left) = next_event(&self.events, now());
        counted(CALENDAR, &[(left.to_string(), level)])
    }

    fn click(&mut self, _: &str) {
        self.source.open(self.events.iter().find(|e| e.0 > now()));
    }
}

fn main() {
    let calendar = Calendar { source: platform::Source::new(), events: Vec::new(), read: false, due: Due::now() };
    module::run(calendar, Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_event_levels() {
        let events = parse("1000.0\tb\n100.5\ta\n1000.0\tc\nnoise\n10000.0\td\n");
        assert_eq!(events[0], (100.5, "a".to_string()));
        assert_eq!(next_event(&events, -800.0), (Level::Warn, 4)); // 15 min left
        assert_eq!(next_event(&events, 500.0), (Level::Crit, 3)); // 8 min left
        assert_eq!(next_event(&events, 1001.0), (Level::Ok, 1)); // 150 min left
        assert_eq!(next_event(&events, 20000.0), (Level::Ok, 0));
    }

    #[test]
    fn empty_link_is_kept() {
        assert_eq!(parse("5\t\n6\thttps://x\n"), vec![(5.0, String::new()), (6.0, "https://x".to_string())]);
    }
}

//! How many timed events are left today, coloured by the time to the next one. A click opens that event.

use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use module::{counted, level, Block, Due, Level, Module};

const CALENDAR: char = '\u{f073}'; // nf-fa calendar

// Today's remaining timed events, one "start-epoch<TAB>event id" line each. Reads through kitty's calendar
// permission (Privacy & Security > Calendars), since kitty starts the bar.
const EVENTS_JS: &str = r#"
ObjC.import("EventKit");
const s = $.EKEventStore.alloc.init, now = $.NSDate.date;
const end = $.NSCalendar.currentCalendar.dateBySettingHourMinuteSecondOfDateOptions(23, 59, 59, now, 0);
const evs = ObjC.unwrap(s.eventsMatchingPredicate(s.predicateForEventsWithStartDateEndDateCalendars(now, end, s.calendarsForEntityType(0)))) || [];
evs.filter(e => !e.allDay && e.startDate.timeIntervalSinceDate(now) > 0)
   .map(e => e.startDate.timeIntervalSince1970 + "\t" + e.eventIdentifier.js).join("\n")
"#;

/// (start, EventKit id)
type Event = (f64, String);

fn events() -> io::Result<Vec<Event>> {
    let out = module::output("osascript", &["-l", "JavaScript", "-e", EVENTS_JS])?;
    Ok(parse(&out))
}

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
    events: Vec<Event>,
    due: Due,
}

impl Module for Calendar {
    fn blocks(&mut self) -> Vec<Block> {
        // The minutes left are counted on every update; the calendar itself is read every 10 minutes.
        if self.due.passed() {
            self.due.after(600);
            if let Ok(events) = events() {
                self.events = events;
            }
        }
        let (level, left) = next_event(&self.events, now());
        counted(CALENDAR, &[(left.to_string(), level)])
    }

    /// Calendar's ical://ekevent URL opens an event by its EventKit id; it is not documented.
    fn click(&mut self, _: &str) {
        match self.events.iter().find(|e| e.0 > now()) {
            Some((_, id)) => module::spawn("open", &[&format!("ical://ekevent/{id}?method=show&options=more")]),
            None => module::spawn("open", &["-a", "Calendar"]),
        }
    }
}

fn main() {
    module::run(Calendar { events: Vec::new(), due: Due::now() }, Duration::from_secs(2));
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
}

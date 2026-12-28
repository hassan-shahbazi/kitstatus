//! The events of macOS Calendar, read through EventKit.

use std::io;

use crate::{parse, Event};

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

pub struct Source;

impl Source {
    pub fn new() -> Self {
        Source
    }

    pub fn events(&self) -> io::Result<Vec<Event>> {
        let out = module::output("osascript", &["-l", "JavaScript", "-e", EVENTS_JS])?;
        Ok(parse(&out))
    }

    /// Calendar's ical://ekevent URL opens an event by its EventKit id; it is not documented.
    pub fn open(&self, next: Option<&Event>) {
        match next {
            Some((_, id)) => module::spawn("open", &[&format!("ical://ekevent/{id}?method=show&options=more")]),
            None => module::spawn("open", &["-a", "Calendar"]),
        }
    }
}

//! The events of an iCal address: calendar COMMAND [CLICK]. COMMAND is a program, without arguments, that prints the
//! address; it runs on every read and nothing is stored. The helper calendar-events beside this program reads it. A click
//! opens the next event's link, or runs the shell command CLICK when there is none.

use std::io;

use crate::{parse, Event};

pub struct Source {
    command: String,
    click: Option<String>,
}

impl Source {
    pub fn new() -> Self {
        Source { command: module::arg(1, "address command"), click: std::env::args().nth(2) }
    }

    pub fn events(&self) -> io::Result<Vec<Event>> {
        let address = module::output(&self.command, &[])?;
        let address = address.trim();
        if address.is_empty() {
            return Err(io::Error::other("no address"));
        }
        let helper = std::env::current_exe()?.with_file_name("calendar-events");
        let (code, out) = module::output_with_stdin(&helper.to_string_lossy(), &[], address)?;
        match code {
            0 => Ok(parse(&out)),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::Error::other("calendar-events failed")),
        }
    }

    pub fn open(&self, next: Option<&Event>) {
        match (next, &self.click) {
            (Some((_, link)), _) if !link.is_empty() => module::open(link),
            (_, Some(click)) => module::spawn("sh", &["-c", click]),
            _ => {}
        }
    }
}

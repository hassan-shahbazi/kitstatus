//! The displays under Sway: when a panel per display must open again.

use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::{displays_moved, Event};

/// None: the compositor sizes a panel for its own display, so it opens at its real height.
pub fn scales() -> Vec<f64> {
    Vec::new()
}

fn displays() -> Vec<String> {
    let outputs = module::json_output("swaymsg", &["-r", "-t", "get_outputs"]);
    let active = outputs.as_array().into_iter().flatten().filter(|o| o["active"] == true);
    active.filter_map(|o| o["name"].as_str().map(String::from)).collect()
}

pub fn watch_displays(display: String, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let mut old = Vec::new();
        loop {
            let now = displays();
            if displays_moved(&old, &now, &display) {
                let _ = tx.send(Event::DisplaysChanged);
            }
            if !now.is_empty() {
                old = now;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

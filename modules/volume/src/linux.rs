//! The default sink through pactl: volume <pactl>. A click mutes or unmutes it.

use std::time::Duration;

use module::{Block, Level, Module};

use crate::volume_icon;

struct Volume(String);

impl Module for Volume {
    fn blocks(&mut self) -> Vec<Block> {
        let read = |args: &[&str]| module::output(&self.0, args).unwrap_or_default();
        let state = state(&read(&["get-sink-volume", "@DEFAULT_SINK@"]), &read(&["get-sink-mute", "@DEFAULT_SINK@"]));
        state.map(|(pct, muted)| Block::new(Level::Ok, volume_icon(pct as f32 / 100.0, muted))).into_iter().collect()
    }

    fn click(&mut self, _: &str) {
        module::spawn(&self.0, &["set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
    }
}

/// The first percent of get-sink-volume's output and whether get-sink-mute's ends in "yes" (its language is the user's).
fn state(volume: &str, mute: &str) -> Option<(u32, bool)> {
    let pct = volume.split_whitespace().find_map(|w| w.strip_suffix('%')?.parse().ok())?;
    Some((pct, mute.trim().ends_with("yes")))
}

pub fn main() {
    let pactl = module::arg(1, "pactl");
    // Only sink and server events: pactl's own calls cause client events, which would loop.
    module::watch(&pactl, &["subscribe"], |line| {
        if line.contains(" on sink #") || line.contains(" on server") {
            module::wake();
        }
    });
    module::run(Volume(pactl), Duration::from_secs(60));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_and_mute() {
        let volume = "Volume: front-left: 42598 /  65% / -11.22 dB,   front-right: 42598 /  65% / -11.22 dB\n        balance 0.00\n";
        assert_eq!(state(volume, "Mute: no\n"), Some((65, false)));
        assert_eq!(state(volume, "Mute: yes\n"), Some((65, true)));
        assert_eq!(state("", "Mute: no\n"), None);
    }
}

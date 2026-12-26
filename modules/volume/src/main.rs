//! The default output's volume: a crossed speaker while muted, else a speaker and a bar in six steps.

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

// Font Awesome's speakers fill the cell like the other icons; the Material Design ones are drawn small.
const SPEAKERS: [char; 3] = ['\u{f027}', '\u{efcf}', '\u{f028}']; // nf-fa volume_low, volume, volume_up: 1 to 3 waves
const BARS: [char; 6] = ['▁', '▂', '▃', '▅', '▆', '█'];
const MUTED: char = '\u{eee8}'; // nf-fa volume_xmark

fn volume_icon(volume: f32, muted: bool) -> String {
    match (volume * 100.0).round() as usize {
        _ if muted => MUTED.into(),
        0 => MUTED.into(),
        pct => {
            let step = (pct * 6 / 101).min(5);
            format!("{}  {}", SPEAKERS[step / 2], BARS[step]) // two spaces: the wide speaker covers the first
        }
    }
}

fn main() {
    platform::main();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_icons() {
        assert_eq!(volume_icon(0.0, false), MUTED.to_string());
        assert_eq!(volume_icon(0.5, true), MUTED.to_string());
        let shown = |v| volume_icon(v, false);
        assert_eq!([0.01, 0.16, 0.17].map(shown), ["\u{f027}  ▁", "\u{f027}  ▁", "\u{f027}  ▂"]);
        assert_eq!([0.5, 0.51, 1.0, 1.5].map(shown), ["\u{efcf}  ▃", "\u{efcf}  ▅", "\u{f028}  █", "\u{f028}  █"]);
    }
}

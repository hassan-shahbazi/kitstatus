//! The default output's volume as an icon: muted, low, middle or high.

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "linux.rs")]
mod platform;

// Font Awesome's speakers fill the cell like the other icons; the Material Design ones are drawn small.
const VOLUME: [char; 3] = ['\u{f026}', '\u{f027}', '\u{f028}']; // nf-fa volume_off (no waves), _low, _high: a third each
const MUTED: char = '\u{eee8}'; // nf-fa volume_xmark

fn volume_icon(volume: f32, muted: bool) -> char {
    match (volume * 100.0).round() as usize {
        _ if muted => MUTED,
        0 => MUTED,
        pct => VOLUME[(pct * 3 / 101).min(2)],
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
        assert_eq!(volume_icon(0.0, false), MUTED);
        assert_eq!(volume_icon(0.5, true), MUTED);
        assert_eq!([0.01, 0.5, 1.0, 1.5].map(|v| volume_icon(v, false)), [VOLUME[0], VOLUME[1], VOLUME[2], VOLUME[2]]);
    }
}

//! /sys/class/power_supply.

use std::fs;
use std::time::Duration;

pub const EVERY: Duration = Duration::from_secs(10);

/// The first battery's percent and whether it is discharging; a mouse's battery reports the scope "Device".
pub fn power() -> Option<(u64, bool)> {
    fs::read_dir("/sys/class/power_supply").ok()?.flatten().find_map(|e| {
        let read = |f: &str| fs::read_to_string(e.path().join(f)).ok().map(|s| s.trim().to_string());
        if read("type")? != "Battery" || read("scope").as_deref() == Some("Device") {
            return None;
        }
        Some((read("capacity")?.parse().ok()?, read("status")? == "Discharging"))
    })
}

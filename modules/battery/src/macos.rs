//! IOKit's internal battery.

use std::time::Duration;

use module::cf::{cfstr, int, items, string, CFDictionaryGetValue, CFRef, CFRelease};

pub const EVERY: Duration = Duration::from_secs(60);

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> CFRef;
    fn IOPSCopyPowerSourcesList(blob: CFRef) -> CFRef;
    fn IOPSGetPowerSourceDescription(blob: CFRef, source: CFRef) -> CFRef;
}

/// The battery's percent and whether it powers the Mac; None without a battery. Keys from IOPSKeys.h.
pub fn power() -> Option<(u64, bool)> {
    unsafe {
        let blob = IOPSCopyPowerSourcesInfo();
        if blob.is_null() {
            return None;
        }
        let list = IOPSCopyPowerSourcesList(blob);
        let keys = ["Type", "Current Capacity", "Max Capacity", "Power Source State"].map(cfstr);
        let found = items(list).into_iter().find_map(|source| {
            let d = IOPSGetPowerSourceDescription(blob, source);
            if d.is_null() || string(CFDictionaryGetValue(d, keys[0])) != "InternalBattery" {
                return None;
            }
            let [now, max] = [keys[1], keys[2]].map(|k| int(CFDictionaryGetValue(d, k)));
            Some((now? as u64 * 100 / (max? as u64).max(1), string(CFDictionaryGetValue(d, keys[3])) == "Battery Power"))
        });
        for k in keys {
            CFRelease(k);
        }
        if !list.is_null() {
            CFRelease(list);
        }
        CFRelease(blob);
        found
    }
}

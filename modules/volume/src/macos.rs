//! The default output device through CoreAudio: a headphones icon with the headset's battery level, and the
//! volume. A click mutes or unmutes it.

use std::ffi::c_void;
use std::ptr::null;
use std::time::Duration;

use module::cf::{string, CFRef, CFRelease};
use module::{level, Block, Due, Level, Module};
use serde_json::Value;

use crate::volume_icon;

const HEADPHONES: char = '\u{f02cb}'; // nf-md headphones

#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyData(
        id: u32,
        addr: *const Address,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: *mut u32,
        data: *mut c_void,
    ) -> i32;
}

const MUTE: &str = "set volume output muted not (output muted of (get volume settings))";

const fn code(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

/// A property of object id as T; None when the object has no such property.
fn get<T: Default>(id: u32, selector: &[u8; 4], scope: &[u8; 4]) -> Option<T> {
    let addr = Address { selector: code(selector), scope: code(scope), element: 0 };
    let mut value = T::default();
    let mut size = std::mem::size_of::<T>() as u32;
    let status = unsafe { AudioObjectGetPropertyData(id, &addr, 0, null(), &mut size, (&mut value as *mut T).cast()) };
    (status == 0).then_some(value)
}

struct Output {
    name: String,
    volume: Option<f32>, // None when the device has no volume control, as most DisplayPort monitors
    muted: bool,
    headphones: bool,
    bluetooth: bool,
}

fn output() -> Option<Output> {
    let id: u32 = get(1, b"dOut", b"glob")?; // the system object's default output device
    let transport: u32 = get(id, b"tran", b"glob").unwrap_or(0);
    let bluetooth = transport == code(b"blue") || transport == code(b"blea");
    // The built-in output reports a plugged-in jack as the "hdpn" data source.
    let jack = transport == code(b"bltn") && get::<u32>(id, b"ssrc", b"outp") == Some(code(b"hdpn"));
    let name = get::<usize>(id, b"lnam", b"glob").filter(|&p| p != 0).map_or_else(String::new, |cf| {
        let name = unsafe { string(cf as CFRef) };
        unsafe { CFRelease(cf as CFRef) };
        name
    });
    Some(Output {
        name,
        volume: get(id, b"vmvc", b"outp"),
        muted: get::<u32>(id, b"mute", b"outp").unwrap_or(0) != 0,
        headphones: bluetooth || jack,
        bluetooth,
    })
}

/// The lowest earbud or headset battery percent of the named device in system_profiler's
/// SPBluetoothDataType JSON; None when it reports no battery.
fn battery(profiler: &Value, name: &str) -> Option<u64> {
    profiler
        .pointer("/SPBluetoothDataType/0/device_connected")?
        .as_array()?
        .iter()
        .filter_map(Value::as_object)
        .flat_map(|d| d.iter())
        .find(|(n, _)| n.trim() == name)?
        .1
        .as_object()?
        .iter()
        .filter(|(k, _)| ["device_batteryLevelMain", "device_batteryLevelLeft", "device_batteryLevelRight"].contains(&k.as_str()))
        .filter_map(|(_, v)| v.as_str()?.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()) // "100\u{a0}%"
        .min()
}

struct Volume {
    headset: Option<u64>, // battery percent of the Bluetooth output at the last read
    due: Due,
}

impl Module for Volume {
    fn blocks(&mut self) -> Vec<Block> {
        let output = output();
        if self.due.passed() {
            self.due.after(60);
            // system_profiler only runs while Bluetooth audio is on.
            self.headset = output.as_ref().filter(|o| o.bluetooth).and_then(|o| {
                battery(&module::json_output("system_profiler", &["SPBluetoothDataType", "-json"]), &o.name)
            });
        }
        let Some(o) = output else { return Vec::new() };
        let headphones = o.headphones.then(|| {
            let level = self.headset.map_or(Level::Ok, |pct| level(100.0 - pct as f64, 50.0, 85.0));
            Block::new(level, HEADPHONES)
        });
        let volume = o.volume.map(|v| Block::new(Level::Ok, volume_icon(v, o.muted)));
        headphones.into_iter().chain(volume).collect()
    }

    fn click(&mut self, _: &str) {
        module::spawn("osascript", &["-e", MUTE]);
    }
}

pub fn main() {
    module::run(Volume { headset: None, due: Due::now() }, Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn headset_battery() {
        let p = json!({"SPBluetoothDataType": [{"device_connected": [
            {"MX Vertical": {"device_batteryLevelMain": "100\u{a0}%"}},
            {"FreeArc ": {"device_batteryLevelLeft": "40\u{a0}%", "device_batteryLevelRight": "60\u{a0}%", "device_batteryLevelCase": "5\u{a0}%"}},
            {"WH-CH720N": {"device_minorType": "Headset"}},
        ]}]});
        assert_eq!(battery(&p, "FreeArc"), Some(40));
        assert_eq!(battery(&p, "WH-CH720N"), None);
        assert_eq!(battery(&p, "AirPods"), None);
    }
}
//! Whether a VPN is connected: vpn <part of its service name>. A click connects or disconnects it.

use std::ffi::{c_int, c_void};
use std::ptr::{null, null_mut};
use std::time::Duration;

use module::cf::{cfstr, items, string, CFRef, CFRelease};
use module::{Block, Due, Level, Module, DIM};

const ON: char = '\u{f0565}'; // nf-md shield_check
const OFF: char = '\u{f099e}'; // nf-md shield_off
const CONNECTED: c_int = 2; // kSCNetworkConnectionConnected

#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCNetworkConnectionCreateWithServiceID(
        alloc: CFRef,
        service: CFRef,
        callout: *const c_void,
        context: *mut c_void,
    ) -> CFRef;
    fn SCNetworkConnectionGetStatus(conn: CFRef) -> c_int;
    fn SCNetworkConnectionStart(conn: CFRef, options: CFRef, linger: u8) -> u8;
    fn SCNetworkConnectionStop(conn: CFRef, force: u8) -> u8;
    fn SCPreferencesCreate(alloc: CFRef, name: CFRef, prefs_id: CFRef) -> CFRef;
    fn SCNetworkServiceCopyAll(prefs: CFRef) -> CFRef;
    fn SCNetworkServiceGetName(service: CFRef) -> CFRef;
    fn SCNetworkServiceGetServiceID(service: CFRef) -> CFRef;
}

/// The id of the first network service whose name contains name, case aside.
fn service(name: &str) -> Option<String> {
    unsafe {
        let label = cfstr("kitstatus");
        let prefs = SCPreferencesCreate(null(), label, null());
        CFRelease(label);
        if prefs.is_null() {
            return None;
        }
        let services = SCNetworkServiceCopyAll(prefs);
        let id = items(services)
            .into_iter()
            .find(|&s| string(SCNetworkServiceGetName(s)).to_lowercase().contains(name))
            .map(|s| string(SCNetworkServiceGetServiceID(s)));
        if !services.is_null() {
            CFRelease(services);
        }
        CFRelease(prefs);
        id
    }
}

struct Vpn {
    name: String,
    conn: CFRef,
    due: Due,
}

impl Vpn {
    fn connected(&self) -> bool {
        !self.conn.is_null() && unsafe { SCNetworkConnectionGetStatus(self.conn) } == CONNECTED
    }
}

impl Module for Vpn {
    fn blocks(&mut self) -> Vec<Block> {
        // The service is looked up once; its status is then a Mach call per update.
        if self.conn.is_null() && self.due.passed() {
            self.due.after(60);
            if let Some(id) = service(&self.name) {
                let id = cfstr(&id);
                self.conn = unsafe { SCNetworkConnectionCreateWithServiceID(null(), id, null(), null_mut()) };
                unsafe { CFRelease(id) };
            }
        }
        vec![if self.connected() { Block::new(Level::Ok, ON) } else { Block::new(DIM, OFF) }]
    }

    /// The connection lingers, so it outlives the bar.
    fn click(&mut self, _: &str) {
        if self.conn.is_null() {
            return;
        }
        unsafe {
            if self.connected() {
                SCNetworkConnectionStop(self.conn, 1);
            } else {
                SCNetworkConnectionStart(self.conn, null(), 1);
            }
        }
    }
}

fn main() {
    let name = module::arg(1, "service name").trim().to_lowercase();
    module::run(Vpn { name, conn: null(), due: Due::now() }, Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore] // compares with scutil on a Mac with a VPN; run with --ignored
    fn service_matches_scutil() {
        let list = module::output("scutil", &["--nc", "list"]).unwrap();
        let line = list.lines().find(|l| l.contains("(com.")).expect("a VPN service");
        let name = line.split('"').nth(1).unwrap().to_lowercase();
        assert!(line.contains(&service(&name).expect("found")));
    }
}

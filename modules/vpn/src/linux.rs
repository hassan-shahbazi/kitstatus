//! A VPN through its own command: vpn <nordlayer | mullvad | tailscale>. A click connects or disconnects
//! mullvad and tailscale; nordlayer cannot connect without the id of a gateway.

use std::time::Duration;

use module::{Block, Module};
use serde_json::Value;

use crate::vpn_blocks;

#[derive(Clone, Copy)]
enum Vpn {
    Nordlayer,
    Mullvad,
    Tailscale,
}

impl Vpn {
    fn gateway(self) -> Option<String> {
        match self {
            Vpn::Nordlayer => nordlayer(&module::output("nordlayer", &["status"]).unwrap_or_default()),
            Vpn::Mullvad => mullvad(&module::json_output("mullvad", &["status", "--json"])),
            Vpn::Tailscale => tailscale(&module::json_output("tailscale", &["status", "--json"])),
        }
    }
}

impl Module for Vpn {
    fn blocks(&mut self) -> Vec<Block> {
        vpn_blocks(self.gateway())
    }

    fn click(&mut self, _: &str) {
        let connected = self.gateway().is_some();
        match self {
            Vpn::Nordlayer => {}
            Vpn::Mullvad => module::spawn("mullvad", &[if connected { "disconnect" } else { "connect" }]),
            Vpn::Tailscale => module::spawn("tailscale", &[if connected { "down" } else { "up" }]),
        }
    }
}

fn nordlayer(status: &str) -> Option<String> {
    let field = |name| status.lines().find_map(|l| l.strip_prefix(name)).map(str::trim);
    (field("VPN:") == Some("Connected")).then(|| field("Gateway:").unwrap_or_default().to_string())
}

/// The city and country of the relay.
fn mullvad(status: &Value) -> Option<String> {
    let place = &status["details"]["location"];
    let parts: Vec<&str> = ["city", "country"].into_iter().filter_map(|k| place[k].as_str()).collect();
    (status["state"] == "connected").then(|| parts.join(", "))
}

/// The exit node, if one is in use.
fn tailscale(status: &Value) -> Option<String> {
    let exit = status["Peer"].as_object().and_then(|peers| peers.values().find(|p| p["ExitNode"] == true));
    (status["BackendState"] == "Running")
        .then(|| exit.and_then(|p| p["HostName"].as_str()).unwrap_or_default().to_string())
}

pub fn main() {
    let vpn = match module::arg(1, "nordlayer, mullvad or tailscale").as_str() {
        "nordlayer" => Vpn::Nordlayer,
        "mullvad" => Vpn::Mullvad,
        "tailscale" => Vpn::Tailscale,
        other => {
            eprintln!("unknown VPN: {other}");
            std::process::exit(2);
        }
    };
    module::run(vpn, Duration::from_secs(5));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nordlayer_gateway() {
        let status = "\r\x1b[2K[-] Getting status...\r\x1b[2KLogin: Logged in [a@b.c d]\nVPN: Connected\nCurrent network: wifi\n\
                      Gateway: Example Gateway: Finland\nServer address: 192.0.2.1\n";
        assert_eq!(nordlayer(status), Some("Example Gateway: Finland".into()));
        assert_eq!(nordlayer(&status.replace("VPN: Connected", "VPN: Not connected")), None);
        assert_eq!(nordlayer(""), None);
    }

    #[test]
    fn mullvad_gateway() {
        let place = json!({"city": "Gothenburg", "country": "Sweden"});
        let status = |state| json!({"state": state, "details": {"location": place}});
        assert_eq!(mullvad(&status("connected")), Some("Gothenburg, Sweden".into()));
        assert_eq!(mullvad(&status("disconnected")), None); // it then holds the user's own place
        assert_eq!(mullvad(&json!({"state": "connected", "details": {"location": null}})), Some("".into()));
        assert_eq!(mullvad(&Value::Null), None);
    }

    #[test]
    fn tailscale_gateway() {
        let status = |state, exit| json!({"BackendState": state, "Peer": {"a": {"HostName": "nas", "ExitNode": false}, "b": {"HostName": "vps", "ExitNode": exit}}});
        assert_eq!(tailscale(&status("Running", true)), Some("vps".into()));
        assert_eq!(tailscale(&status("Running", false)), Some("".into()));
        assert_eq!(tailscale(&status("Stopped", false)), None);
        assert_eq!(tailscale(&json!({"BackendState": "Running", "Peer": null})), Some("".into()));
    }
}

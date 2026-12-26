//! Sway's active xkb layout: keyboard <layout name>=<text>...

use std::sync::{Arc, Mutex};
use std::time::Duration;

use module::{Block, Level, Module};
use serde_json::Value;

struct Keyboard {
    layout: Arc<Mutex<String>>,
    texts: Vec<(String, String)>,
}

impl Module for Keyboard {
    fn blocks(&mut self) -> Vec<Block> {
        let layout = self.layout.lock().unwrap();
        let text = self.texts.iter().find(|t| t.0 == *layout).map_or(layout.as_str(), |t| t.1.as_str());
        if text.is_empty() { Vec::new() } else { vec![Block::new(Level::Ok, text)] }
    }

    fn click(&mut self, _: &str) {
        module::spawn("swaymsg", &["input", "type:keyboard", "xkb_switch_layout", "next"]);
    }
}

/// The first keyboard's layout in get_inputs.
fn first_layout(inputs: &Value) -> Option<String> {
    let keyboard = inputs.as_array()?.iter().find(|i| i["type"] == "keyboard")?;
    keyboard["xkb_active_layout_name"].as_str().map(Into::into)
}

/// The new layout in an input event.
fn layout_change(event: &str) -> Option<String> {
    let event: Value = serde_json::from_str(event).ok()?;
    if event["change"] != "xkb_layout" || event["input"]["type"] != "keyboard" {
        return None;
    }
    event["input"]["xkb_active_layout_name"].as_str().map(Into::into)
}

pub fn main() {
    let texts = std::env::args().skip(1).filter_map(|a| a.split_once('=').map(|(k, v)| (k.into(), v.into()))).collect();
    let initial = first_layout(&module::json_output("swaymsg", &["-r", "-t", "get_inputs"])).unwrap_or_default();
    let layout = Arc::new(Mutex::new(initial));
    let shared = layout.clone();
    // Each keyboard has its own layout, so the last one switched counts.
    module::watch("swaymsg", &["-m", "-r", "-t", "subscribe", r#"["input"]"#], move |line| {
        if let Some(name) = layout_change(line) {
            *shared.lock().unwrap() = name;
            module::wake();
        }
    });
    module::run(Keyboard { layout, texts }, Duration::from_secs(60));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn layout_from_inputs_and_events() {
        let inputs = json!([
            {"identifier": "1:1:Power_Button", "type": "switch"},
            {"identifier": "1133:50503:Logitech_K850", "type": "keyboard", "xkb_active_layout_name": "English (US)"},
        ]);
        assert_eq!(first_layout(&inputs), Some("English (US)".into()));
        assert_eq!(first_layout(&Value::Null), None);
        let event = |change: &str, kind: &str| json!({"change": change, "input": {"type": kind, "xkb_active_layout_name": "Finnish"}}).to_string();
        assert_eq!(layout_change(&event("xkb_layout", "keyboard")), Some("Finnish".into()));
        assert_eq!(layout_change(&event("xkb_layout", "pointer")), None);
        assert_eq!(layout_change(&event("added", "keyboard")), None);
        assert_eq!(layout_change("not json"), None);
    }
}

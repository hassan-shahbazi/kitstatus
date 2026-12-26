//! The Sway workspaces on this display, the current one in yellow and an urgent one in the critical colours, and
//! the active binding mode after them. A click switches to a workspace.

use std::time::Duration;

use module::{json_output, Block, Color, Level, Module};
use serde_json::Value;

struct Sway(String);

impl Module for Sway {
    fn blocks(&mut self) -> Vec<Block> {
        let mode = json_output("swaymsg", &["-r", "-t", "get_binding_state"]);
        let mut blocks = blocks(&json_output("swaymsg", &["-r", "-t", "get_workspaces"]), &self.0);
        blocks.extend(mode["name"].as_str().filter(|&m| m != "default").map(|m| Block::new(Level::Warn, m)));
        blocks
    }

    fn click(&mut self, name: &str) {
        if name.is_empty() {
            return; // the binding mode
        }
        let name = name.replace('\\', "\\\\").replace('"', "\\\"");
        module::spawn("swaymsg", &[&format!("workspace --no-auto-back-and-forth \"{name}\"")]);
    }
}

fn blocks(workspaces: &Value, output: &str) -> Vec<Block> {
    let on_output = workspaces.as_array().into_iter().flatten().filter(|w| w["output"] == output);
    on_output
        .map(|w| {
            let name = w["name"].as_str().unwrap_or_default();
            let (level, bold) = match (w["urgent"] == true, w["visible"] == true) {
                (true, _) => (Level::Crit, false),
                (_, true) => (Level::Tint(Color::Palette(3)), true),
                _ => (Level::Ok, false),
            };
            Block { bold, instance: name.into(), ..Block::new(level, name).joined() }
        })
        .collect()
}

fn main() {
    // Sway's workspace and mode events; ends the module with Sway.
    module::watch("swaymsg", &["-m", "-t", "subscribe", r#"["workspace","mode"]"#], |_| module::wake());
    module::run(Sway(std::env::var("KITSTATUS_OUTPUT").unwrap_or_default()), Duration::from_secs(60));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn workspaces_on_output() {
        let ws = |name: &str, output: &str, visible: bool, urgent: bool| json!({"name": name, "output": output, "visible": visible, "urgent": urgent});
        let all = json!([ws("1", "DP-1", true, false), ws("2", "DP-1", false, false), ws("3", "DP-2", true, false), ws("4: x", "DP-1", false, true)]);
        let shown: Vec<_> = blocks(&all, "DP-1").into_iter().map(|b| (b.instance, b.level, b.bold)).collect();
        assert_eq!(
            shown,
            [
                ("1".to_string(), Level::Tint(Color::Palette(3)), true),
                ("2".to_string(), Level::Ok, false),
                ("4: x".to_string(), Level::Crit, false),
            ]
        );
        assert_eq!(blocks(&Value::Null, "DP-1"), vec![]);
    }
}

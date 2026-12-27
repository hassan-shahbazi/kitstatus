//! How many windows Sway's scratchpad hides, or the dimmed icon alone: scratchpad [click command]. A click runs the
//! click command.

use std::time::Duration;

use module::{counted, json_output, Block, Level, Module};
use serde_json::Value;

const HIDDEN: char = '\u{f05b0}'; // nf-md window_minimize

struct Scratchpad {
    click: Option<String>,
}

impl Module for Scratchpad {
    fn blocks(&mut self) -> Vec<Block> {
        let tree = json_output("swaymsg", &["-r", "-t", "get_tree"]);
        counted(HIDDEN, &[(hidden(&tree).to_string(), Level::Ok)])
    }

    fn click(&mut self, _: &str) {
        if let Some(click) = &self.click {
            module::spawn("sh", &["-c", click]);
        }
    }
}

fn children<'a>(node: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    node[key].as_array().into_iter().flatten()
}

/// The windows on the workspace where Sway keeps the scratchpad.
fn hidden(tree: &Value) -> usize {
    let workspaces = children(tree, "nodes").flat_map(|output| children(output, "nodes"));
    workspaces.filter(|w| w["name"] == "__i3_scratch").map(windows).sum()
}

/// The windows in a container; only a window has a pid.
fn windows(node: &Value) -> usize {
    let inside: usize = children(node, "nodes").chain(children(node, "floating_nodes")).map(windows).sum();
    inside + usize::from(node["pid"].is_number())
}

/// Titles change often and never move a window.
fn moves_windows(event: &str) -> bool {
    serde_json::from_str::<Value>(event).is_ok_and(|e| e["change"] != "title")
}

fn main() {
    // Sway's window events; ends the module with Sway.
    module::watch("swaymsg", &["-m", "-r", "-t", "subscribe", r#"["window"]"#], |line| {
        if moves_windows(line) {
            module::wake();
        }
    });
    module::run(Scratchpad { click: std::env::args().nth(1) }, Duration::from_secs(60));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hidden_windows() {
        let window = || json!({"type": "floating_con", "pid": 7, "nodes": [], "floating_nodes": []});
        let group = json!({"type": "floating_con", "nodes": [window(), window()], "floating_nodes": []});
        let tree = |scratch: Value| {
            json!({"nodes": [
                {"name": "__i3", "nodes": [{"name": "__i3_scratch", "nodes": [], "floating_nodes": scratch}]},
                {"name": "DP-1", "nodes": [{"name": "1", "nodes": [window()], "floating_nodes": [window()]}]},
            ]})
        };
        assert_eq!(hidden(&tree(json!([]))), 0);
        assert_eq!(hidden(&tree(json!([window(), group]))), 3);
        assert_eq!(hidden(&Value::Null), 0);
    }

    #[test]
    fn events() {
        assert!(moves_windows(r#"{"change": "move", "container": {}}"#));
        assert!(!moves_windows(r#"{"change": "title", "container": {}}"#));
        assert!(!moves_windows("not json"));
    }
}

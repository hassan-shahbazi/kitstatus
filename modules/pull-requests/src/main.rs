//! How many of the viewer's open pull requests, drafts aside, failed and how many are ready to merge:
//! pull-requests <gh>. A click opens GitHub's pull request inbox.

use std::time::Duration;

use module::{counted, Block, Color, Level, Module};
use serde_json::Value;

const PULL_REQUEST: char = '\u{f02a4}'; // nf-md github
const GREEN: Level = Level::Tint(Color::Palette(2));
// On Linux a browser started from here would end with the bar, so systemd starts it.
const OPEN: &[&str] =
    if cfg!(target_os = "macos") { &["open"] } else { &["systemd-run", "--user", "--quiet", "xdg-open"] };
const QUERY: &str = "query{viewer{pullRequests(states:OPEN,first:100){nodes{isDraft reviewDecision mergeStateStatus \
    commits(last:1){nodes{commit{statusCheckRollup{state}}}}}}}}";

struct PullRequests {
    gh: String,
    counts: (usize, usize),
}

impl Module for PullRequests {
    fn blocks(&mut self) -> Vec<Block> {
        // a failed read (offline, gh logged out) keeps the last counts
        let reply = module::json_output(&self.gh, &["api", "graphql", "-f", &format!("query={QUERY}")]);
        self.counts = counts(&reply).unwrap_or(self.counts);
        let (failed, ready) = self.counts;
        counted(PULL_REQUEST, &[(failed.to_string(), Level::Crit), (ready.to_string(), GREEN)])
    }

    fn click(&mut self, _: &str) {
        module::spawn(OPEN[0], &[&OPEN[1..], &["https://github.com/pulls/inbox"]].concat());
    }
}

/// (failed, ready): pull requests with failing checks or changes requested, and ones ready to merge.
fn counts(reply: &Value) -> Option<(usize, usize)> {
    let prs = reply.pointer("/data/viewer/pullRequests/nodes")?.as_array()?;
    let checks = |p: &Value| p.pointer("/commits/nodes/0/commit/statusCheckRollup/state").and_then(Value::as_str).map(String::from);
    let (mut failed, mut ready) = (0, 0);
    for p in prs.iter().filter(|p| p["isDraft"] == false) {
        if p["reviewDecision"] == "CHANGES_REQUESTED" || matches!(checks(p).as_deref(), Some("FAILURE" | "ERROR")) {
            failed += 1;
        } else if p["mergeStateStatus"] == "CLEAN" {
            // CLEAN is GitHub's "ready to merge": no conflicts, required checks passed and reviews approved.
            ready += 1;
        }
    }
    Some((failed, ready))
}

fn main() {
    module::run(PullRequests { gh: module::arg(1, "gh path"), counts: (0, 0) }, Duration::from_secs(120));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pr(draft: bool, review: &str, merge: &str, checks: &str) -> Value {
        json!({"isDraft": draft, "reviewDecision": review, "mergeStateStatus": merge,
               "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": checks}}}]}})
    }

    fn reply(prs: &[Value]) -> Value {
        json!({"data": {"viewer": {"pullRequests": {"nodes": prs}}}})
    }

    #[test]
    fn pr_counts() {
        let clean = pr(false, "APPROVED", "CLEAN", "SUCCESS");
        let failed = pr(false, "REVIEW_REQUIRED", "BLOCKED", "FAILURE");
        let rejected = pr(false, "CHANGES_REQUESTED", "BLOCKED", "SUCCESS");
        let pending = pr(false, "REVIEW_REQUIRED", "BLOCKED", "PENDING");
        let draft = pr(true, "", "DIRTY", "FAILURE");
        assert_eq!(counts(&reply(&[clean.clone(), clean, failed, rejected, pending, draft])), Some((2, 2)));
        assert_eq!(counts(&reply(&[])), Some((0, 0)));
        assert_eq!(counts(&json!({"errors": []})), None);
    }
}
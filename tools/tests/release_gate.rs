use serde_json::{Value, json};
use tools::release_gate::{PROTECTED_FILES, reason_for_approval};

fn pull(number: u32, label: &str) -> Value {
    json!({ "number": number, "merged_at": "2026-12-30", "base": { "ref": "main" }, "labels": [{ "name": label }] })
}

fn marked() -> Value {
    pull(1, "auto-release")
}

struct GitHub {
    deployed: Vec<u64>,
    status: &'static str,
    files: Value,
    total: Option<u64>,
    pulls: Vec<(&'static str, Vec<Value>)>,
}

impl Default for GitHub {
    fn default() -> Self {
        Self {
            deployed: vec![1],
            status: "ahead",
            files: json!([{ "filename": "src/client/app.rs" }]),
            total: None,
            pulls: vec![("aaaaaaa", vec![marked()]), ("bbbbbbb", vec![marked()])],
        }
    }
}

impl GitHub {
    fn get(&self, path: &str) -> Result<Value, String> {
        if path.contains("/deployments?") {
            return Ok(json!([{ "id": 2, "sha": "newer" }, { "id": 1, "sha": "live" }]));
        }
        if path.contains("/statuses") {
            let id: u64 = path.split("/deployments/").nth(1).unwrap().split('/').next().unwrap().parse().unwrap();
            let states: &[&str] = if self.deployed.contains(&id) { &["inactive", "success"] } else { &["waiting"] };
            return Ok(states.iter().map(|s| json!({ "state": s })).collect());
        }
        if path.contains("/compare/live...head") {
            let commits: Vec<Value> = self.pulls.iter().map(|(sha, _)| json!({ "sha": sha })).collect();
            let total = self.total.unwrap_or(commits.len() as u64);
            return Ok(
                json!({ "status": self.status, "total_commits": total, "commits": commits, "files": self.files }),
            );
        }
        let found = self.pulls.iter().find(|(sha, _)| path.ends_with(&format!("/commits/{sha}/pulls")));
        found.map(|(_, pulls)| json!(pulls)).ok_or_else(|| format!("unexpected {path}"))
    }

    fn why(self) -> Option<String> {
        reason_for_approval("o/r", "head", |path| self.get(path)).unwrap()
    }
}

fn says(reason: Option<String>, part: &str) {
    assert!(reason.as_deref().is_some_and(|r| r.contains(part)), "{reason:?} should mention {part}");
}

#[test]
fn is_allowed_when_everything_since_production_was_requested_work() {
    assert_eq!(GitHub::default().why(), None);
}

#[test]
fn is_refused_when_an_earlier_unapproved_merge_would_ride_along() {
    let pulls = vec![("aaaaaaa", vec![pull(5, "dependencies")]), ("bbbbbbb", vec![marked()])];
    says(GitHub { pulls, ..Default::default() }.why(), "#5");
}

#[test]
fn is_refused_for_a_direct_commit_an_unmerged_pull_request_or_another_base() {
    let mut unmerged = marked();
    unmerged["merged_at"] = Value::Null;
    let mut elsewhere = marked();
    elsewhere["base"]["ref"] = json!("dev");
    for found in [vec![], vec![unmerged], vec![elsewhere]] {
        let pulls = vec![("aaaaaaa", found)];
        says(GitHub { pulls, ..Default::default() }.why(), "did not come from");
    }
}

#[test]
fn is_refused_when_the_rules_change() {
    let mut guarded = vec![".github/workflows/deploy.yml", ".claude/commands/process-submissions.md"];
    guarded.extend(PROTECTED_FILES);
    for file in guarded {
        says(GitHub { files: json!([{ "filename": file }]), ..Default::default() }.why(), "release rules changed");
        let renamed = json!([{ "filename": "x", "previous_filename": file }]);
        says(GitHub { files: renamed, ..Default::default() }.why(), "release rules changed");
    }
}

#[test]
fn guards_files_that_exist() {
    for file in PROTECTED_FILES {
        assert!(tools::root().join(file).is_file(), "{file}");
    }
}

#[test]
fn is_refused_when_it_cannot_see_everything() {
    says(GitHub { deployed: vec![], ..Default::default() }.why(), "no earlier successful");
    says(GitHub { status: "diverged", ..Default::default() }.why(), "not ahead");
    says(GitHub { total: Some(400), ..Default::default() }.why(), "too many");
}

#[test]
fn fails_rather_than_allows_when_github_cannot_be_read() {
    let refused = reason_for_approval("o/r", "head", |_| Err("HTTP 403".into()));
    assert!(refused.unwrap_err().contains("403"));
}

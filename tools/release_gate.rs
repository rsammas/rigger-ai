//! Decides whether production may deploy without the owner's approval.
//! Automatic only if every commit since the last successful production deploy came from a merged pull
//! request labelled "auto-release", and none of the files that set these rules changed.
//! Anything it cannot establish means approval is needed.
use serde_json::Value;

pub const LABEL: &str = "auto-release";

/// Whole folders, then single files, that decide what may go out by itself.
const PROTECTED_FOLDERS: [&str; 2] = [".github/", ".claude/"];
pub const PROTECTED_FILES: [&str; 8] = [
    "CLAUDE.md",
    "development/PROCESS.md",
    "tools/Cargo.toml",
    "tools/lib.rs",
    "tools/release_gate.rs",
    "tools/bin/release-gate.rs",
    "tools/submissions.rs",
    "tools/bin/submissions.rs",
];

fn protected(file: &str) -> bool {
    PROTECTED_FOLDERS.iter().any(|folder| file.starts_with(folder)) || PROTECTED_FILES.contains(&file)
}

fn list(value: Value, what: &str) -> Result<Vec<Value>, String> {
    match value {
        Value::Array(items) => Ok(items),
        _ => Err(format!("GitHub did not list the {what}")),
    }
}

/// Returns why approval is needed, or None if the release may go out by itself.
/// `get` reads a GitHub API path. An error means the job fails, which also stops the release.
pub fn reason_for_approval(
    repo: &str,
    sha: &str,
    get: impl Fn(&str) -> Result<Value, String>,
) -> Result<Option<String>, String> {
    let mut base = None;
    let deployments = get(&format!("/repos/{repo}/deployments?environment=production&per_page=30"))?;
    for deployment in list(deployments, "deployments")? {
        let statuses = get(&format!("/repos/{repo}/deployments/{}/statuses?per_page=100", deployment["id"]))?;
        if list(statuses, "statuses")?.iter().any(|s| s["state"] == "success") {
            base = deployment["sha"].as_str().map(str::to_string);
            break;
        }
    }
    let Some(base) = base else { return Ok(Some("no earlier successful production deploy was found".into())) };

    let diff = get(&format!("/repos/{repo}/compare/{base}...{sha}?per_page=250"))?;
    if diff["status"] != "ahead" {
        let status = diff["status"].as_str().unwrap_or("unknown");
        return Ok(Some(format!("this commit is not ahead of the one in production ({status})")));
    }
    // The API truncates long comparisons; a part that was not seen cannot be vouched for.
    let (Some(commits), Some(files)) = (diff["commits"].as_array(), diff["files"].as_array()) else {
        return Ok(Some("too many changes to check".into()));
    };
    if diff["total_commits"].as_u64() != Some(commits.len() as u64) || files.len() >= 300 {
        return Ok(Some("too many changes to check".into()));
    }
    let guarded = files
        .iter()
        .flat_map(|f| [f["filename"].as_str(), f["previous_filename"].as_str()])
        .flatten()
        .find(|f| protected(f));
    if let Some(file) = guarded {
        return Ok(Some(format!("the release rules changed ({file})")));
    }

    for commit in commits {
        let commit = commit["sha"].as_str().unwrap_or_default();
        let pulls: Vec<Value> = list(get(&format!("/repos/{repo}/commits/{commit}/pulls"))?, "pull requests")?
            .into_iter()
            .filter(|p| p["merged_at"].is_string() && p["base"]["ref"] == "main")
            .collect();
        if pulls.is_empty() {
            let short: String = commit.chars().take(7).collect();
            return Ok(Some(format!("commit {short} did not come from a merged pull request")));
        }
        let marked = |p: &Value| p["labels"].as_array().is_some_and(|l| l.iter().any(|l| l["name"] == LABEL));
        if let Some(unmarked) = pulls.iter().find(|p| !marked(p)) {
            return Ok(Some(format!("pull request #{} is not labelled {LABEL}", unmarked["number"])));
        }
    }
    Ok(None)
}

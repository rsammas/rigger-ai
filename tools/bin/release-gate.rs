//! Writes needs_approval to GITHUB_OUTPUT. See tools/release_gate.rs for the rule.
use serde_json::Value;
use std::io::Write;
use tools::release_gate::reason_for_approval;

fn main() -> Result<(), String> {
    let set = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));
    let (repo, sha, token) = (set("GITHUB_REPOSITORY")?, set("GITHUB_SHA")?, set("GITHUB_TOKEN")?);
    let get = |path: &str| -> Result<Value, String> {
        let mut response = ureq::get(format!("https://api.github.com{path}"))
            .header("Authorization", &format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "release-gate")
            .call()
            .map_err(|e| format!("GitHub {path}: {e}"))?;
        let body = response.body_mut().with_config().limit(64 * 1024 * 1024).read_to_string();
        serde_json::from_str(&body.map_err(|e| e.to_string())?).map_err(|e| format!("GitHub {path}: {e}"))
    };
    let reason = reason_for_approval(&repo, &sha, get)?;
    match &reason {
        Some(reason) => println!("Production needs approval: {reason}"),
        None => println!("Production will deploy without approval"),
    }
    if let Ok(file) = std::env::var("GITHUB_OUTPUT") {
        let mut out = std::fs::OpenOptions::new().append(true).create(true).open(file).map_err(|e| e.to_string())?;
        writeln!(out, "needs_approval={}", reason.is_some()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

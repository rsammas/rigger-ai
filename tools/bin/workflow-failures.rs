//! Lists Cloudflare Workflow runs that errored recently, in production and staging.
//! Needs CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID. Writes a report to the file named in REPORT.
use std::env;
use time::OffsetDateTime;
use tools::workflow_failures::find_failures;

fn get(url: &str, token: &str) -> Result<(u16, Option<serde_json::Value>), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut response =
        agent.get(url).header("Authorization", &format!("Bearer {token}")).call().map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_string().ok().and_then(|text| serde_json::from_str(&text).ok());
    Ok((status, body))
}

fn main() -> Result<(), String> {
    let set = |name: &str| env::var(name).ok().filter(|v| !v.is_empty());
    let (Some(account), Some(token)) = (set("CLOUDFLARE_ACCOUNT_ID"), set("CLOUDFLARE_API_TOKEN")) else {
        return Err("Set CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_API_TOKEN".into());
    };
    let found = find_failures(&account, &token, 7, OffsetDateTime::now_utc(), &get)?;
    println!("{} errored workflow run(s) in the last 7 hours", found.len());
    if !found.is_empty() {
        let lines: Vec<String> =
            found.iter().map(|f| format!("- `{}` run `{}`, started {}", f.workflow, f.id, f.at)).collect();
        let report = format!(
            "Workflow runs that errored:\n\n{}\n\nOpen Workers & Pages → Workflows in the Cloudflare dashboard for the error.\n",
            lines.join("\n")
        );
        println!("{report}");
        if let Some(file) = set("REPORT") {
            std::fs::write(file, report).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

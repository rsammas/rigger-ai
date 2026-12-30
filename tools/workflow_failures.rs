//! Cloudflare Workflow runs that errored recently, in production and staging.
use serde_json::Value;
use time::OffsetDateTime;

pub const WORKFLOWS: [&str; 2] = ["rigging-workflow", "rigging-workflow-staging"];

#[derive(Debug, PartialEq)]
pub struct Failure {
    pub workflow: String,
    pub id: String,
    pub at: String,
}

/// Answers a GET of `url` with the status code and the body, if it was JSON.
pub type Request<'a> = dyn Fn(&str, &str) -> Result<(u16, Option<Value>), String> + 'a;

fn iso(at: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second(),
        at.millisecond()
    )
}

pub fn find_failures(
    account: &str,
    token: &str,
    hours: i64,
    now: OffsetDateTime,
    request: &Request,
) -> Result<Vec<Failure>, String> {
    let since = iso(now - time::Duration::hours(hours)).replace(':', "%3A");
    let mut found = Vec::new();
    for workflow in WORKFLOWS {
        let url = format!(
            "https://api.cloudflare.com/client/v4/accounts/{account}/workflows/{workflow}/instances?status=errored&date_start={since}&per_page=100"
        );
        let (status, body) = request(&url, token)?;
        let body = body.unwrap_or_default();
        // A failed lookup must not look like "no failures".
        let runs = body["result"].as_array().filter(|_| (200..300).contains(&status) && body["success"] == true);
        let Some(runs) = runs else {
            let errors = body.get("errors").map_or_else(|| "\"\"".to_string(), Value::to_string);
            return Err(format!("Could not list {workflow}: HTTP {status} {errors}"));
        };
        let text = |run: &Value, key: &str| run[key].as_str().unwrap_or_default().to_string();
        found.extend(runs.iter().map(|run| Failure {
            workflow: workflow.to_string(),
            id: text(run, "id"),
            at: text(run, "created_on"),
        }));
    }
    Ok(found)
}

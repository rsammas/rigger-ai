//! Checks a deployed app: the page loads, the workflow finishes and the real model answers.
//! Usage: cargo run -p tools --bin smoke -- <url, or the file wrangler wrote to WRANGLER_OUTPUT_FILE_PATH>
//! Each run makes one Workers AI call and erases the test crew afterwards.
use serde_json::{Value, json};
use shared::types::Status;
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};
use tools::agent_client::{Account, AgentClient, sign_up};
use tools::pages;

fn target(arg: &str) -> Result<String, String> {
    let Ok(output) = std::fs::read_to_string(arg) else { return Ok(arg.to_string()) };
    let found = output
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|entry| entry["type"] == "deploy")
        .flat_map(|entry| entry["targets"].as_array().cloned().unwrap_or_default())
        .filter_map(|t| t.as_str().map(str::to_string))
        .find(|t| t.contains(".workers.dev"))
        .ok_or("The deploy reported no workers.dev address")?;
    Ok(if found.starts_with("http") { found } else { format!("https://{found}") })
}

/// Connects to the crew's agent. For a few seconds after a deploy a request can still reach the version before,
/// whose messages may differ, and the socket stays on that version. So a silent one is replaced.
fn connect(url: &str, account: &mut Option<Account>) -> Result<AgentClient, String> {
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        // The version before may not have accounts, so signing up is retried too.
        let signed_in = match account {
            Some(account) => Ok(&*account),
            None => sign_up(url).map(|new| &*account.insert(new)),
        };
        let attempt = signed_in.and_then(|account| AgentClient::connect(url, account)).and_then(|mut client| {
            client.until("the first state", Duration::from_secs(10), |_| true)?;
            Ok(client)
        });
        match attempt {
            Ok(client) => return Ok(client),
            Err(error) if Instant::now() > end => return Err(error),
            Err(error) => {
                println!("waiting for the new version: {error}");
                sleep(Duration::from_secs(5));
            }
        }
    }
}

fn exercise(client: &mut AgentClient) -> Result<(), String> {
    client.analyze(&json!({
        "crewName": "Smoke test", "boat": "8+", "sex": "men", "age": "open", "weightClass": "heavy", "level": "club",
        "riggerType": "wing-bow", "blade": "smoothie", "erg2k": "6:30", "technique": "solid", "load": "ok",
        "stroke": "ok", "fade": false, "conditions": "neutral", "current": {},
    }))?;
    client.until("the workflow", Duration::from_secs(180), |s| {
        s.status == Status::Error || (s.status == Status::Idle && s.recommendation.is_some())
    })?;
    let state = client.state();
    if state.status != Status::Idle {
        return Err(state.step.clone());
    }
    println!("ok - workflow calculated and saved the numbers");
    if state.explanation.as_deref().is_none_or(|e| e.contains("AI explanation is unavailable")) {
        return Err("Workers AI did not answer".into());
    }
    println!("ok - the model explained them");
    Ok(())
}

fn run() -> Result<(), String> {
    let url = target(&std::env::args().nth(1).ok_or("Give a URL or a wrangler output file")?)?;
    // A first deploy can take a little while to start answering.
    let end = Instant::now() + Duration::from_secs(90);
    while let Err(error) = pages::check(&url) {
        if Instant::now() > end {
            return Err(format!("Timed out waiting for the page at {url}: {error}"));
        }
        sleep(Duration::from_millis(500));
    }
    println!("ok - page is served at {url}");

    let mut client = connect(&url, &mut None)?;
    let result = exercise(&mut client);
    if let Err(error) = client.reset() {
        eprintln!("could not erase the test crew: {error}");
    }
    client.close();
    result
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

//! Runs the built app in the local Workers runtime with a stand-in model.
//! Usage: npm run build && npm run test:e2e. Set CLOUDFLARE_ENV=staging to test the staging settings.
use serde_json::{Value, json};
use shared::types::{AgentState, Load, Role, Status};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitCode, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};
use tools::agent_client::{Account, AgentClient, authenticate, random_workspace, sign_up};
use tools::{pages, wrangler};

const PORT: u16 = 8799;
const WAIT: Duration = Duration::from_secs(30);
/// The app-wide daily limit for this run: more than the checks before the limit test use.
const AI_LIMIT: usize = 12;

/// `wrangler dev` and the processes it starts, stopped when this is dropped.
struct Server {
    child: Child,
    log: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let group = format!("-{}", self.child.id());
        let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
        let _ = self.child.wait();
    }
}

fn serve() -> Result<Server, String> {
    let root = tools::root();
    let io = |e: std::io::Error| e.to_string();
    let text = fs::read_to_string(root.join("wrangler.jsonc")).map_err(io)?;
    let config = wrangler::parse(&text).map_err(|e| e.to_string())?;
    let env = std::env::var("CLOUDFLARE_ENV").ok().filter(|e| !e.is_empty());
    let mut config = wrangler::environment(&config, env.as_deref());
    if let Some(map) = config.as_object_mut() {
        map.remove("ai");
        map.insert("services".into(), json!([{ "binding": "AI", "service": "fake-ai" }]));
        map.insert("vars".into(), json!({ "DAILY_AI_LIMIT": AI_LIMIT.to_string() }));
    }
    fs::write(root.join("wrangler.e2e.json"), config.to_string()).map_err(io)?;
    let _ = fs::remove_dir_all(root.join(".wrangler/e2e"));
    fs::create_dir_all(root.join(".wrangler")).map_err(io)?;
    let log = root.join(".wrangler/e2e.log");
    let out = fs::File::create(&log).map_err(io)?;
    let port = PORT.to_string();
    let child = Command::new("npx")
        .args(["wrangler", "dev", "-c", "wrangler.e2e.json", "-c", "test/fake-ai/wrangler.jsonc"])
        .args(["--port", &port, "--persist-to", ".wrangler/e2e"])
        .current_dir(&root)
        // The environment is already merged into wrangler.e2e.json. Left set, Wrangler would apply it again and
        // rename the stand-in model to fake-ai-staging, which the AI binding does not point at.
        .env_remove("CLOUDFLARE_ENV")
        .stdin(Stdio::null())
        .stdout(out.try_clone().map_err(io)?)
        .stderr(out)
        .process_group(0)
        .spawn()
        .map_err(io)?;
    Ok(Server { child, log })
}

fn ensure(condition: bool, what: &str) -> Result<(), String> {
    if condition { Ok(()) } else { Err(format!("failed: {what}")) }
}

/// The agent allows one request per 1.5 s.
fn gap() {
    sleep(Duration::from_millis(1600));
}

fn connect(base: &str, account: &Account) -> Result<AgentClient, String> {
    let mut client = AgentClient::connect(base, account)?;
    client.until("the first state", WAIT, |_| true)?;
    Ok(client)
}

fn last_message(state: &AgentState) -> &str {
    state.messages.last().map_or("", |m| &m.text)
}

fn status_of(request: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> u16 {
    match request {
        Ok(response) => response.status().as_u16(),
        Err(ureq::Error::StatusCode(code)) => code,
        Err(_) => 0,
    }
}

fn checks() -> Result<(), String> {
    let base = format!("http://127.0.0.1:{PORT}");
    let mut passed = 0;
    let mut ok = |name: &str| {
        passed += 1;
        println!("ok - {name}");
    };

    let end = Instant::now() + Duration::from_secs(60);
    while let Err(error) = pages::check(&base) {
        ensure(Instant::now() < end, &format!("server: {error}"))?;
        sleep(Duration::from_millis(150));
    }
    ok("the page, its script and its WebAssembly are served");

    let guessable = format!("{base}/agents/rigging-agent/guessable");
    ensure(status_of(ureq::get(&guessable).call()) == 404, "guessable names are rejected")?;
    let account = sign_up(&base)?;
    let signed = Some(account.cookie.as_str());
    ensure(AgentClient::connect_to(&base, "guessable", signed).is_err(), "no socket for a guessable name")?;
    ok("guessable workspace names are rejected");

    let route = format!("{base}/agents/rigging-agent/{}", account.workspace);
    let post = |url: &str| status_of(ureq::post(url).header("Cookie", &account.cookie).send("{}"));
    ensure(post(&route) == 404, "plain requests do not reach the object")?;
    ensure(post(&format!("{route}/internal/save")) == 404, "internal routes are closed")?;
    ok("plain requests do not reach the object");

    let stranger = sign_up(&base)?;
    let theirs = Some(stranger.cookie.as_str());
    ensure(AgentClient::connect_to(&base, &account.workspace, None).is_err(), "no socket without signing in")?;
    ensure(AgentClient::connect_to(&base, &account.workspace, theirs).is_err(), "no socket for another's crew")?;
    ensure(AgentClient::connect_to(&base, &random_workspace(), signed).is_err(), "no socket for an unowned id")?;
    ensure(status_of(ureq::get(&route).call()) == 401, "plain requests need a session too")?;
    let me = format!("{base}/agents/auth/me");
    ensure(status_of(ureq::get(&me).header("Cookie", &account.cookie).call()) == 200, "the session is known")?;
    let elsewhere = ureq::get(&me).header("Cookie", &account.cookie).header("Origin", "https://example.com");
    ensure(status_of(elsewhere.call()) == 403, "another site cannot use the cookie")?;
    ok("a crew is reached only by the account that owns it");

    let login =
        |password: &str| authenticate(&base, "login", &json!({ "username": account.username, "password": password }));
    ensure(login("not-the-password").is_err_and(|e| e.contains("Wrong username or password")), "wrong password")?;
    let again = login(&account.password)?;
    ensure(again.workspace == account.workspace && again.cookie != account.cookie, "the same crew, a new session")?;
    let child = format!("{route}/sub/rigging-agent/account-budget");
    ensure(status_of(ureq::get(&child).header("Cookie", &account.cookie).call()) == 404, "no child objects")?;
    ensure(
        AgentClient::connect_to(&base, &format!("{}/sub/rigging-agent/x", account.workspace), signed).is_err(),
        "no child sockets",
    )?;
    let mut open = connect(&base, &again)?;
    let out = ureq::post(&format!("{base}/agents/auth/logout")).header("Cookie", &again.cookie).send_empty();
    ensure(status_of(out) == 204, "signed out")?;
    ensure(
        open.until("the socket to close", WAIT, |_| false).is_err_and(|e| !e.starts_with("Timed out")),
        "sign-out closes sockets",
    )?;
    ensure(AgentClient::connect(&base, &again).is_err(), "the ended session is refused")?;
    let taken = json!({ "username": account.username, "password": "another-password" });
    ensure(authenticate(&base, "signup", &taken).is_err_and(|e| e.contains("taken")), "names are unique")?;
    let claim = json!({ "username": "claimant", "password": "another-password", "claim": account.workspace });
    ensure(authenticate(&base, "signup", &claim)?.workspace != account.workspace, "an owned crew is not taken over")?;
    let old = random_workspace();
    let moving = json!({ "username": "returning", "password": "another-password", "claim": old });
    ensure(authenticate(&base, "signup", &moving)?.workspace == old, "a crew from before accounts moves in")?;
    for _ in 0..10 {
        ensure(login("not-the-password").is_err(), "wrong password")?;
    }
    ensure(login(&account.password).is_err_and(|e| e.contains("15 minutes")), "guessing is locked out")?;
    ok("sign-in, sign-out, unique names and the wrong-password lock work");

    let profile = json!({
        "crewName": "Varsity", "boat": "8+", "sex": "men", "age": "open", "weightClass": "heavy", "level": "club",
        "riggerType": "wing-bow", "blade": "smoothie", "erg2k": "6:30", "technique": "solid", "load": "ok",
        "stroke": "ok", "fade": false, "conditions": "neutral", "current": { "spread": 85, "inboard": 115, "length": 376 },
    });
    let mut a = connect(&base, &account)?;

    let mut bad: Value = profile.clone();
    bad["erg2k"] = json!("fast");
    ensure(a.analyze(&bad).is_err_and(|e| e.contains("2k times")), "bad input is explained")?;
    ok("bad input is rejected with a readable message");

    a.analyze(&profile)?;
    a.until("workflow result", WAIT, |s| s.status == Status::Idle && s.recommendation.is_some())?;
    let state = a.state();
    let t = &state.recommendation.as_ref().ok_or("no recommendation")?.targets;
    ensure((t.spread, t.inboard, t.length) == (84.0, 114.0, 374.0), "the targets")?;
    let explanation = state.explanation.as_deref().unwrap_or_default();
    ensure(explanation.starts_with("FAKE @cf/meta/llama-3.3"), "the explanation")?;
    ensure(state.history.len() == 1, "one history entry")?;
    ok("workflow calculates, explains and saves");

    gap();
    a.chat("hello")?;
    ensure(a.chat("again").is_err_and(|e| e.contains("Slow down")), "the second request is refused")?;
    ok("rapid requests are throttled");

    a.until("chat reply", WAIT, |s| s.messages.len() == 2)?;
    ensure(a.state().messages[1].role == Role::Assistant, "the reply is the assistant's")?;
    ok("chat answers and remembers the exchange");

    gap();
    a.chat("The load felt heavy today")?;
    a.until("chat-driven rerun", WAIT, |s| s.history.len() == 2 && s.status == Status::Idle)?;
    let state = a.state();
    ensure(state.profile.as_ref().is_some_and(|p| p.load == Load::Heavy), "the load is saved")?;
    let rec = state.recommendation.as_ref().ok_or("no recommendation")?;
    ensure(rec.targets.length == 370.0, "the new length")?;
    ensure(rec.load_change_pct.is_some_and(|p| p < 0.0), "a heavy report must lighten the current rig")?;
    a.until("result posted to chat", WAIT, |s| last_message(s).starts_with("Updated:"))?;
    ok("a chat message updates the crew and reruns the workflow");

    gap();
    a.chat("It still feels heavy")?;
    a.until("repeat reply", WAIT, |s| last_message(s).contains("already recorded as heavy"))?;
    ensure(a.state().history.len() == 2, "no rerun")?;
    ok("a repeated load report is answered without a rerun");

    for attempt in [
        json!({ "type": "state", "state": { "profile": null } }),
        json!({ "type": "cf_agent_state", "state": {} }),
        json!({ "id": 99, "method": "setState", "args": {} }),
    ] {
        a.send_text(&attempt.to_string())?;
    }
    sleep(Duration::from_millis(500));
    let mut b = connect(&base, &account)?;
    ensure(b.state().profile.as_ref().is_some_and(|p| p.load == Load::Heavy), "the profile survives")?;
    ensure(b.state().history.len() == 2, "the history survives")?;
    ok("memory persists across connections and clients cannot overwrite it");

    gap();
    let mut outage = profile.clone();
    outage["crewName"] = json!("Outage Crew");
    b.analyze(&outage)?;
    b.until("fallback", Duration::from_secs(60), |s| {
        s.status == Status::Idle && s.explanation.as_deref().is_some_and(|e| e.contains("unavailable"))
    })?;
    ensure(b.state().recommendation.as_ref().is_some_and(|r| r.targets.length == 374.0), "numbers still arrive")?;
    ok("numbers still arrive when the model is down");

    // saveResult is public for the Workflow, but only the callable methods can be called over the socket. The
    // arguments are what the Workflow would send for the current run, so only that rule stands in the way.
    let now = b.state().clone();
    let args = json!([now.run_id, now.profile, now.recommendation, "forged", false]);
    b.send_text(&json!({ "type": "rpc", "id": "forged", "method": "saveResult", "args": args }).to_string())?;
    sleep(Duration::from_millis(500));
    let c = connect(&base, &account)?;
    ensure(c.state().explanation.as_deref() != Some("forged"), "a client cannot save results")?;
    ok("only the callable methods can be called");

    let mut other = connect(&base, &sign_up(&base)?)?;
    ensure(other.state().profile.is_none(), "a new workspace is empty")?;
    ok("workspaces are isolated");

    let before = b.state().clone();
    b.new_chat()?;
    b.until("new chat", WAIT, |s| s.messages.is_empty())?;
    let after = b.state();
    ensure(after.profile == before.profile && after.history == before.history, "the crew and history are kept")?;
    ensure(after.recommendation == before.recommendation, "the recommendation is kept")?;
    ok("a new chat keeps the crew");

    // Messages are cut at 1000 JavaScript characters, which here falls in the middle of the emoji. The half
    // left over must not be stored: neither the page nor the Rust can read it.
    other.chat(&format!("{}\u{1F6A3}", "a".repeat(999)))?;
    other.until("reply to a cut message", WAIT, |s| s.messages.len() == 2)?;
    ensure(other.state().messages[1].text.starts_with("FAKE"), "the model still answers")?;
    ok("a message cut in the middle of an emoji is still readable");

    b.reset()?;
    b.until("reset", WAIT, |s| s.profile.is_none() && s.history.is_empty())?;
    ok("erase clears memory");

    ensure(AgentClient::connect_to(&base, "account-budget", signed).is_err(), "no socket for the shared count")?;
    // Six requests so far have counted: two recommendations and four chat messages above. New workspaces get
    // round the per-workspace limit, but not this one.
    let mut answered = 6;
    loop {
        let mut fresh = connect(&base, &sign_up(&base)?)?;
        fresh.chat("hello")?;
        fresh.until("a reply", WAIT, |s| s.messages.len() == 2)?;
        if fresh.state().messages[1].text.contains("today's limit") {
            break;
        }
        answered += 1;
        ensure(answered <= AI_LIMIT, "the limit is enforced")?;
    }
    ensure(answered == AI_LIMIT, &format!("{answered} requests were answered, not {AI_LIMIT}"))?;
    ok("the daily AI limit holds across workspaces");

    let mut late = connect(&base, &sign_up(&base)?)?;
    late.analyze(&profile)?;
    late.until("numbers", WAIT, |s| s.status == Status::Idle && s.recommendation.is_some())?;
    ensure(late.state().explanation.as_deref().is_some_and(|e| e.contains("today's limit")), "it says why")?;
    gap();
    late.chat("The load felt heavy today")?;
    late.until("rerun", WAIT, |s| s.history.len() == 2 && s.status == Status::Idle)?;
    ensure(late.state().profile.as_ref().is_some_and(|p| p.load == Load::Heavy), "plain reports still count")?;
    ok("numbers and plain reports still work past the limit");

    println!("\n{passed} end-to-end checks passed");
    Ok(())
}

fn main() -> ExitCode {
    let server = match serve() {
        Ok(server) => server,
        Err(error) => {
            eprintln!("could not start the server: {error}");
            return ExitCode::FAILURE;
        }
    };
    match checks() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            let log = fs::read_to_string(&server.log).unwrap_or_default();
            let tail: String = log.chars().skip(log.chars().count().saturating_sub(5000)).collect();
            eprintln!("{tail}");
            ExitCode::FAILURE
        }
    }
}

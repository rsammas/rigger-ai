//! One Durable Object per crew workspace: state, chat memory and recommendation history.
use crate::bindings::{ai, random_uuid, workflow};
use serde::Deserialize;
use serde_json::{Value, json};
use shared::protocol::{Call, Method, ServerMessage};
use shared::{llm, types::*};
use std::cell::RefCell;
use worker::{
    Date, DurableObject, Env, Error, Method as HttpMethod, Request, Response, Result, SqlStorage, State, WebSocket,
    WebSocketIncomingMessage, WebSocketPair, console_error, durable_object,
};

const MAX_MESSAGES: usize = 40;
const MAX_MESSAGE_BYTES: usize = 16 * 1024;
const MIN_GAP_MS: u64 = 1500;
const MAX_PER_HOUR: usize = 60;
// Earlier versions kept the state in this table and row, so saved crews carry over (and survive a rollback).
const STATE_ROW: &str = "cf_state_row_id";

type CallResult = std::result::Result<(), String>;

#[durable_object]
pub struct RiggingAgent {
    state: State,
    env: Env,
    calls: RefCell<Vec<u64>>,
}

#[derive(Deserialize)]
struct StateRow {
    state: Option<String>,
}

#[derive(Deserialize)]
struct RunRow {
    id: String,
    at: String,
    profile: String,
    rec: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    run_id: String,
    profile: Profile,
    rec: Recommendation,
    explanation: String,
    from_chat: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    run_id: String,
    step: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Failure {
    run_id: String,
    error: String,
}

/// Storage problems are logged; the coach gets a plain message.
fn internal(error: impl std::fmt::Display) -> String {
    console_error!("{error}");
    "Something went wrong. Try again.".to_string()
}

impl DurableObject for RiggingAgent {
    fn new(state: State, env: Env) -> Self {
        let sql = state.storage().sql();
        for table in [
            "CREATE TABLE IF NOT EXISTS cf_agents_state (id TEXT PRIMARY KEY NOT NULL, state TEXT)",
            "CREATE TABLE IF NOT EXISTS runs (id TEXT PRIMARY KEY, at TEXT NOT NULL, profile TEXT NOT NULL, rec TEXT NOT NULL, explanation TEXT NOT NULL)",
        ] {
            if let Err(error) = sql.exec(table, None) {
                console_error!("could not create a table: {error}");
            }
        }
        Self { state, env, calls: RefCell::new(Vec::new()) }
    }

    async fn fetch(&self, mut request: Request) -> Result<Response> {
        if request.method() == HttpMethod::Post {
            let body = request.text().await?;
            match request.path().as_str() {
                "/internal/save" => self.save_result(serde_json::from_str(&body)?)?,
                "/internal/progress" => self.progress(serde_json::from_str(&body)?)?,
                "/internal/error" => self.failed(serde_json::from_str(&body)?)?,
                _ => return Response::error("Not found", 404),
            }
            return Response::ok("ok");
        }
        let workspace = request.path().rsplit('/').next().unwrap_or_default().to_string();
        let pair = WebSocketPair::new()?;
        self.state.accept_web_socket(&pair.server);
        // Remembered on the socket, so it is still known after the object hibernates.
        pair.server.serialize_attachment(&workspace)?;
        self.send(&pair.server, &ServerMessage::State { state: Box::new(self.load()?) })?;
        Response::from_websocket(pair.client)
    }

    async fn websocket_message(&self, ws: WebSocket, message: WebSocketIncomingMessage) -> Result<()> {
        let WebSocketIncomingMessage::String(text) = message else { return Ok(()) };
        if text.len() > MAX_MESSAGE_BYTES {
            return ws.close(Some(1009), Some("Message too large"));
        }
        // Anything that is not a call is ignored: there is no message that writes state.
        let Ok(call) = serde_json::from_str::<Call>(&text) else { return Ok(()) };
        let workspace: String = ws.deserialize_attachment()?.unwrap_or_default();
        let result = match call.method {
            Method::Analyze => self.analyze(&workspace, &call.args).await,
            Method::Chat => self.chat(&workspace, &call.args).await,
            Method::NewChat => self.new_chat(),
            Method::Reset => self.reset(),
        };
        // The browser may have gone while the model was answering.
        let _ = self.send(&ws, &ServerMessage::Reply { id: call.id, error: result.err() });
        Ok(())
    }

    async fn websocket_close(&self, _ws: WebSocket, _code: usize, _reason: String, _clean: bool) -> Result<()> {
        Ok(())
    }

    async fn websocket_error(&self, _ws: WebSocket, error: Error) -> Result<()> {
        console_error!("socket error: {error}");
        Ok(())
    }

    // An earlier version may have left an alarm set; there is nothing to do when it fires.
    async fn alarm(&self) -> Result<Response> {
        Response::ok("ok")
    }
}

impl RiggingAgent {
    fn sql(&self) -> SqlStorage {
        self.state.storage().sql()
    }

    fn load(&self) -> Result<AgentState> {
        let rows: Vec<StateRow> =
            self.sql().exec("SELECT state FROM cf_agents_state WHERE id = ?", vec![STATE_ROW.into()])?.to_array()?;
        match rows.into_iter().next().and_then(|row| row.state) {
            // Fail rather than overwrite a crew that cannot be read.
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => Ok(AgentState::default()),
        }
    }

    /// Saves the state and sends it to every open page. Callers must not await between load and store.
    fn store(&self, state: AgentState) -> Result<()> {
        let json = serde_json::to_string(&state)?;
        self.sql().exec(
            "INSERT OR REPLACE INTO cf_agents_state (id, state) VALUES (?, ?)",
            vec![STATE_ROW.into(), json.into()],
        )?;
        let message = ServerMessage::State { state: Box::new(state) };
        for ws in self.state.get_websockets() {
            let _ = self.send(&ws, &message);
        }
        Ok(())
    }

    fn update(&self, change: impl FnOnce(&mut AgentState)) -> Result<()> {
        let mut state = self.load()?;
        change(&mut state);
        self.store(state)
    }

    fn send(&self, ws: &WebSocket, message: &ServerMessage) -> Result<()> {
        ws.send_with_str(serde_json::to_string(message)?)
    }

    /// Caps model spend per workspace.
    fn throttle(&self) -> CallResult {
        let now = Date::now().as_millis();
        let mut calls = self.calls.borrow_mut();
        calls.retain(|t| now.saturating_sub(*t) < 3_600_000);
        if now.saturating_sub(calls.last().copied().unwrap_or(0)) < MIN_GAP_MS {
            return Err("Slow down a moment and try again.".into());
        }
        if calls.len() >= MAX_PER_HOUR {
            return Err("Hourly limit reached for this crew.".into());
        }
        calls.push(now);
        Ok(())
    }

    fn say(&self, id: String, role: Role, text: String) -> Result<()> {
        let mut state = self.load()?;
        if state.messages.iter().any(|m| m.id == id) {
            return Ok(());
        }
        state.messages.push(ChatMessage { id, role, text });
        let extra = state.messages.len().saturating_sub(MAX_MESSAGES);
        state.messages.drain(..extra);
        self.store(state)
    }

    async fn analyze(&self, workspace: &str, input: &Value) -> CallResult {
        let profile = parse_profile(input)?;
        self.throttle()?;
        self.start_run(workspace, profile, false).await
    }

    async fn start_run(&self, workspace: &str, profile: Profile, from_chat: bool) -> CallResult {
        let run_id = random_uuid();
        self.update(|s| {
            s.profile = Some(profile.clone());
            s.status = Status::Running;
            s.step = "Calculating".into();
            s.run_id = Some(run_id.clone());
        })
        .map_err(internal)?;
        let params = json!({ "workspace": workspace, "runId": run_id, "profile": profile, "fromChat": from_chat });
        let started = match workflow(&self.env) {
            Ok(binding) => binding.start(&run_id, params).await,
            Err(error) => Err(error),
        };
        if let Err(error) = started {
            self.update(|s| {
                s.status = Status::Error;
                s.step = "Could not start the analysis. Try again.".into();
            })
            .map_err(internal)?;
            return Err(internal(error));
        }
        Ok(())
    }

    /// Called by the workflow. Safe to retry; results from a superseded run are dropped.
    fn save_result(&self, saved: Saved) -> Result<()> {
        let Saved { run_id, profile, rec, explanation, from_chat } = saved;
        let mut state = self.load()?;
        if state.run_id.as_deref() != Some(&run_id) {
            return Ok(());
        }
        self.sql().exec(
            "INSERT OR IGNORE INTO runs (id, at, profile, rec, explanation) VALUES (?, ?, ?, ?, ?)",
            vec![
                run_id.as_str().into(),
                String::from(js_sys::Date::new_0().to_iso_string()).into(),
                serde_json::to_string(&profile)?.into(),
                serde_json::to_string(&rec)?.into(),
                explanation.as_str().into(),
            ],
        )?;
        let rows: Vec<RunRow> =
            self.sql().exec("SELECT id, at, profile, rec FROM runs ORDER BY at DESC LIMIT 8", None)?.to_array()?;
        state.history = rows
            .into_iter()
            .map(|row| {
                let p: Profile = serde_json::from_str(&row.profile)?;
                let targets = serde_json::from_str::<Recommendation>(&row.rec)?.targets;
                Ok(HistoryItem {
                    id: row.id,
                    at: row.at,
                    crew_name: p.crew_name,
                    boat: p.boat,
                    spread: targets.spread,
                    inboard: targets.inboard,
                    length: targets.length,
                })
            })
            .collect::<Result<_>>()?;
        let t = rec.targets.clone();
        let text = format!(
            "Updated: spread/span {}, inboard {}, length {}, height {} cm.\n\n{explanation}",
            t.spread, t.inboard, t.length, t.height
        );
        state.profile = Some(profile);
        state.recommendation = Some(rec);
        state.explanation = Some(explanation);
        state.status = Status::Idle;
        state.step = String::new();
        self.store(state)?;
        if from_chat {
            self.say(run_id, Role::Assistant, text)?;
        }
        Ok(())
    }

    fn progress(&self, progress: Progress) -> Result<()> {
        let mut state = self.load()?;
        if state.run_id.as_deref() != Some(&progress.run_id) || state.status != Status::Running {
            return Ok(());
        }
        state.step = progress.step;
        self.store(state)
    }

    fn failed(&self, failure: Failure) -> Result<()> {
        console_error!("workflow failed {} {}", failure.run_id, failure.error);
        let mut state = self.load()?;
        if state.run_id.as_deref() != Some(&failure.run_id) {
            return Ok(());
        }
        state.status = Status::Error;
        state.step = "The analysis failed. Try again.".into();
        self.store(state)
    }

    async fn chat(&self, workspace: &str, input: &Value) -> CallResult {
        let mut length = 0;
        // Cut as the browser counts a field's maxlength.
        let text: String = input
            .as_str()
            .unwrap_or_default()
            .trim()
            .chars()
            .take_while(|c| {
                length += c.len_utf16();
                length <= 1000
            })
            .collect();
        if text.is_empty() {
            return Err("Type a message first.".into());
        }
        self.throttle()?;
        let asked = random_uuid();
        self.say(asked.clone(), Role::User, text.clone()).map_err(internal)?;

        let model = ai(&self.env);
        if let Some(profile) = self.load().map_err(internal)?.profile {
            let (changes, failure) = match &model {
                Ok(model) => llm::extract_changes(model, &text, &profile).await,
                Err(error) => return Err(internal(error)),
            };
            if let Some(error) = failure {
                console_error!("extraction failed: {error}");
            }
            if !self.still_asked(&asked)? {
                return Ok(());
            }
            if !changes.is_empty()
                && let Some(next) = llm::apply_changes(&profile, &changes)
            {
                let noted = format!("Noted {}. Recalculating.", llm::describe_changes(&changes));
                self.say(random_uuid(), Role::Assistant, noted).map_err(internal)?;
                return self.start_run(workspace, next, true).await;
            }
            // The same report again gives the same numbers, so ask for what has changed instead of guessing.
            let recommendation = self.load().map_err(internal)?.recommendation;
            if changes.is_empty()
                && let Some(again) = llm::repeated_load(&text, &profile)
                && let Some(rec) = recommendation
            {
                let (t, again) = (rec.targets, again.word());
                let reply = format!(
                    "Load is already recorded as {again}, so the numbers stay at spread/span {}, inboard {}, length {} cm. If you have made that change and it still feels {again}, tell me what is on the boat now (spread or span, inboard and length) and I will work from those.",
                    t.spread, t.inboard, t.length
                );
                return self.say(random_uuid(), Role::Assistant, reply).map_err(internal);
            }
        }

        let state = self.load().map_err(internal)?;
        let answer = match &model {
            Ok(model) => {
                llm::answer(model, state.profile.as_ref(), state.recommendation.as_ref(), &state.messages).await
            }
            Err(error) => Err(error.clone()),
        };
        let reply = answer.unwrap_or_else(|error| {
            console_error!("chat failed: {error}");
            "I could not reach the model just now. Try again in a moment.".into()
        });
        if !self.still_asked(&asked)? {
            return Ok(());
        }
        self.say(random_uuid(), Role::Assistant, reply).map_err(internal)
    }

    /// False once the coach has cleared the chat, so an answer still on its way is dropped.
    fn still_asked(&self, id: &str) -> std::result::Result<bool, String> {
        Ok(self.load().map_err(internal)?.messages.iter().any(|m| m.id == id))
    }

    fn new_chat(&self) -> CallResult {
        self.update(|s| s.messages.clear()).map_err(internal)
    }

    fn reset(&self) -> CallResult {
        self.sql().exec("DELETE FROM runs", None).map_err(internal)?;
        self.store(AgentState::default()).map_err(internal)
    }
}

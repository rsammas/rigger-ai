//! The Rust behind the Worker. The agent and the Workflow are TypeScript, because the Cloudflare Agents SDK is,
//! and they call these functions (see core.ts) for the rules, the input checks and everything said to the model.
//! Values cross the boundary as JSON.
#![cfg(target_arch = "wasm32")]

use js_sys::{JSON, Promise};
use serde_json::Value;
use shared::{llm, rules, types};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    /// Workers AI. It is called through its JavaScript method, so a test can stand a service binding in for it.
    pub type AiBinding;

    #[wasm_bindgen(method, catch)]
    fn run(this: &AiBinding, model: &str, input: JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn log_error(message: &str);
}

fn describe(error: JsValue) -> String {
    match error.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => format!("{error:?}"),
    }
}

impl llm::Llm for AiBinding {
    async fn run(&self, model: &str, input: Value) -> Result<Value, String> {
        // Plain JavaScript objects, as the binding expects.
        let input = JSON::parse(&input.to_string()).map_err(describe)?;
        let promise = AiBinding::run(self, model, input).map_err(describe)?;
        let out = JsFuture::from(promise).await.map_err(describe)?;
        let text = JSON::stringify(&out).map_err(describe)?;
        serde_json::from_str(&String::from(text)).map_err(|e| e.to_string())
    }
}

fn error(message: String) -> JsError {
    JsError::new(&message)
}

fn profile(json: &str) -> Result<types::Profile, JsError> {
    types::parse_profile(&serde_json::from_str(json)?).map_err(error)
}

/// The state of a workspace nothing has happened in.
#[wasm_bindgen]
pub fn initial_state() -> Result<String, JsError> {
    Ok(serde_json::to_string(&types::AgentState::default())?)
}

/// Checks what the browser sent. The error says which fields are wrong.
#[wasm_bindgen]
pub fn parse_profile(json: &str) -> Result<String, JsError> {
    Ok(serde_json::to_string(&profile(json)?)?)
}

#[wasm_bindgen]
pub fn calculate(profile_json: &str) -> Result<String, JsError> {
    Ok(serde_json::to_string(&rules::recommend(&profile(profile_json)?))?)
}

#[wasm_bindgen]
pub async fn explain(ai: AiBinding, profile_json: String, rec_json: String) -> Result<String, JsError> {
    let rec: types::Recommendation = serde_json::from_str(&rec_json)?;
    llm::explain(&ai, &profile(&profile_json)?, &rec).await.map_err(error)
}

/// Answers the last chat message from the crew's state.
#[wasm_bindgen]
pub async fn answer(ai: AiBinding, state_json: String) -> Result<String, JsError> {
    let state: types::AgentState = serde_json::from_str(&state_json)?;
    llm::answer(&ai, state.profile.as_ref(), state.recommendation.as_ref(), &state.messages).await.map_err(error)
}

/// Reads a chat message for new facts about an analysed crew. See `llm::Report` for the result.
#[wasm_bindgen]
pub async fn read_report(ai: AiBinding, message: String, state_json: String) -> Result<String, JsError> {
    let state: types::AgentState = serde_json::from_str(&state_json)?;
    let Some(profile) = state.profile else { return Ok(serde_json::to_string(&llm::Report::Answer)?) };
    let (report, failure) = llm::read_report(&ai, &message, &profile, state.recommendation.as_ref()).await;
    if let Some(failure) = failure {
        log_error(&format!("extraction failed: {failure}"));
    }
    Ok(serde_json::to_string(&report)?)
}

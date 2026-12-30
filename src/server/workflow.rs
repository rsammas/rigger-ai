//! What each step of the Workflow does. The class that runs the steps is in shim.mjs, because a
//! Workflow has to be a JavaScript class that extends Cloudflare's WorkflowEntrypoint.
use crate::bindings::AiBinding;
use shared::{llm, rules, types};
use wasm_bindgen::prelude::*;

fn profile(json: &str) -> Result<types::Profile, JsError> {
    let value = serde_json::from_str(json)?;
    types::parse_profile(&value).map_err(|e| JsError::new(&e))
}

#[wasm_bindgen]
pub fn calculate(profile_json: &str) -> Result<String, JsError> {
    Ok(serde_json::to_string(&rules::recommend(&profile(profile_json)?))?)
}

#[wasm_bindgen]
pub async fn explain(ai: AiBinding, profile_json: String, rec_json: String) -> Result<String, JsError> {
    let rec: types::Recommendation = serde_json::from_str(&rec_json)?;
    llm::explain(&ai, &profile(&profile_json)?, &rec).await.map_err(|e| JsError::new(&e))
}

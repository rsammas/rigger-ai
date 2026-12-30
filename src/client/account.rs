//! Signing in. The session is a cookie the page cannot read; these calls make, check and end it.
use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    type Response;

    #[wasm_bindgen(catch, js_name = fetch)]
    async fn fetch(url: &str, init: &JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, getter)]
    fn status(this: &Response) -> u16;

    #[wasm_bindgen(method, catch)]
    async fn text(this: &Response) -> Result<JsValue, JsValue>;
}

#[derive(Debug, Clone)]
pub struct Session {
    pub username: String,
    pub workspace: String,
}

const UNREACHABLE: &str = "Could not reach the app. Try again.";

/// Sends a request to a sign-in route and returns the status and what came back.
async fn request(action: &str, body: Option<Value>) -> Result<(u16, Value), String> {
    let lost = |_| UNREACHABLE.to_string();
    let init = match &body {
        Some(body) => json!({
            "method": "POST",
            "headers": { "Content-Type": "application/json" },
            "body": body.to_string(),
        }),
        None => json!({ "method": "GET" }),
    };
    let init = js_sys::JSON::parse(&init.to_string()).map_err(lost)?;
    let response: Response = fetch(&format!("/agents/auth/{action}"), &init).await.map_err(lost)?.unchecked_into();
    let text = response.text().await.map_err(lost)?.as_string().unwrap_or_default();
    Ok((response.status(), serde_json::from_str(&text).unwrap_or_default()))
}

fn session(answer: &Value) -> Option<Session> {
    Some(Session { username: answer["username"].as_str()?.into(), workspace: answer["workspace"].as_str()?.into() })
}

/// Who this browser is signed in as, if anyone.
pub async fn me() -> Result<Option<Session>, String> {
    match request("me", None).await? {
        (200, answer) => Ok(session(&answer)),
        (401, _) => Ok(None),
        _ => Err(UNREACHABLE.into()),
    }
}

/// Signs in, or creates the account first when `new`.
pub async fn enter(new: bool, username: String, password: String) -> Result<Session, String> {
    let storage = window().local_storage().ok().flatten();
    let mut body = json!({ "username": username, "password": password });
    // The crew this browser used before there were accounts.
    let old = storage.as_ref().and_then(|s| s.get_item("workspace").ok().flatten());
    if new && let Some(old) = old {
        body["claim"] = json!(old);
    }
    let (status, answer) = request(if new { "signup" } else { "login" }, Some(body)).await?;
    match session(&answer) {
        Some(signed_in) if status == 200 => {
            if new && let Some(storage) = storage {
                let _ = storage.remove_item("workspace");
            }
            Ok(signed_in)
        }
        _ => Err(answer["error"].as_str().unwrap_or(UNREACHABLE).into()),
    }
}

pub async fn sign_out() {
    let _ = request("logout", Some(json!({}))).await;
}

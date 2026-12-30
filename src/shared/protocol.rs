//! Messages between the web page (or a script) and the crew's agent, over one WebSocket. This is the part of the
//! Cloudflare Agents SDK's protocol that the app uses: clients call the methods below by name and receive state.
//! They have no message that writes it.
use crate::types::AgentState;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename = "rpc")]
pub struct Call {
    pub id: String,
    pub method: Method,
    pub args: Vec<Value>,
}

impl Call {
    /// `arg` is the method's one argument, or null for a method without one.
    pub fn new(id: u32, method: Method, arg: Value) -> Self {
        Call { id: id.to_string(), method, args: if arg.is_null() { Vec::new() } else { vec![arg] } }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    Analyze,
    Chat,
    /// Clears the chat and keeps the crew.
    NewChat,
    /// Erases the crew, the chat and the history.
    Reset,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum ServerMessage {
    #[serde(rename = "cf_agent_state")]
    State { state: Box<AgentState> },
    /// Answers the call with the same id.
    #[serde(rename = "rpc")]
    Reply {
        id: String,
        success: bool,
        #[serde(default)]
        error: Option<String>,
    },
    /// The SDK sends other messages, such as the agent's name. The app has no use for them.
    #[serde(other)]
    Other,
}

impl ServerMessage {
    /// The outcome of a reply: the method's error message, if it threw.
    pub fn outcome(success: bool, error: Option<String>) -> Result<(), String> {
        if success { Ok(()) } else { Err(error.unwrap_or_else(|| "Something went wrong. Try again.".into())) }
    }
}

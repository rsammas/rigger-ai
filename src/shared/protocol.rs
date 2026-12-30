//! Messages between the web page (or a script) and the crew's Durable Object, over one WebSocket.
//! Clients can only call the methods below. They receive state but have no message that writes it.
use crate::types::AgentState;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Call {
    pub id: u32,
    pub method: Method,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    Analyze,
    Chat,
    /// Clears the chat and keeps the crew.
    NewChat,
    /// Erases the crew, the chat and the history.
    Reset,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ServerMessage {
    State {
        state: Box<AgentState>,
    },
    /// Answers the call with the same id. `error` is absent when it succeeded.
    Reply {
        id: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
}

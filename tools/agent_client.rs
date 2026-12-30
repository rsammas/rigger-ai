//! A small client for the crew's WebSocket, for the tests and scoring.
use serde_json::{Value, json};
use shared::protocol::{Call, Method, ServerMessage};
use shared::types::AgentState;
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

pub struct AgentClient {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    /// The latest state the object sent.
    pub state: Option<AgentState>,
    replies: Vec<(String, Result<(), String>)>,
    next_id: u32,
}

impl AgentClient {
    /// `base` is the app's address, such as https://example.workers.dev.
    pub fn connect(base: &str, workspace: &str) -> Result<Self, String> {
        let (scheme, host) = base.trim_end_matches('/').split_once("://").ok_or("the address needs http or https")?;
        let secure = scheme == "https";
        let host = host.split('/').next().unwrap_or(host);
        let address =
            if host.contains(':') { host.to_string() } else { format!("{host}:{}", if secure { 443 } else { 80 }) };
        let address = address.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address found")?;
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(10)).map_err(|e| e.to_string())?;
        // Short reads, so waiting can be given a deadline.
        stream.set_read_timeout(Some(Duration::from_secs(10))).map_err(|e| e.to_string())?;
        let url = format!("{}://{host}/agents/rigging-agent/{workspace}", if secure { "wss" } else { "ws" });
        let (mut socket, _) = tungstenite::client_tls(url, stream).map_err(|e| e.to_string())?;
        let short = Some(Duration::from_millis(100));
        match socket.get_mut() {
            MaybeTlsStream::Plain(stream) => stream.set_read_timeout(short),
            MaybeTlsStream::Rustls(stream) => stream.sock.set_read_timeout(short),
            _ => Ok(()),
        }
        .map_err(|e| e.to_string())?;
        Ok(Self { socket, state: None, replies: Vec::new(), next_id: 0 })
    }

    /// Handles at most one message from the object, waiting up to 100 ms.
    pub fn poll(&mut self) -> Result<(), String> {
        match self.socket.read() {
            Ok(Message::Text(text)) => match serde_json::from_str(&text).map_err(|e| e.to_string())? {
                ServerMessage::State { state } => self.state = Some(*state),
                ServerMessage::Reply { id, success, error } => {
                    self.replies.push((id, ServerMessage::outcome(success, error)));
                }
                ServerMessage::Other => {}
            },
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(e.to_string()),
        }
        Ok(())
    }

    /// Reads messages until the state passes the check.
    pub fn until(&mut self, what: &str, limit: Duration, check: impl Fn(&AgentState) -> bool) -> Result<(), String> {
        let end = Instant::now() + limit;
        loop {
            if self.state.as_ref().is_some_and(&check) {
                return Ok(());
            }
            if Instant::now() > end {
                return Err(format!("Timed out waiting for {what}"));
            }
            self.poll()?;
        }
    }

    pub fn state(&self) -> &AgentState {
        self.state.as_ref().expect("wait for the first state before reading it")
    }

    pub fn send_text(&mut self, text: &str) -> Result<(), String> {
        self.socket.send(Message::text(text)).map_err(|e| e.to_string())
    }

    /// Calls a method and waits for its answer. An error is what the object said was wrong.
    pub fn call(&mut self, method: Method, args: Value) -> Result<(), String> {
        let id = self.next_id;
        self.next_id += 1;
        self.send_text(&serde_json::to_string(&Call::new(id, method, args)).map_err(|e| e.to_string())?)?;
        let end = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(at) = self.replies.iter().position(|(reply, _)| *reply == id.to_string()) {
                return self.replies.swap_remove(at).1;
            }
            if Instant::now() > end {
                return Err("Timed out waiting for a reply".into());
            }
            self.poll()?;
        }
    }

    pub fn analyze(&mut self, profile: &Value) -> Result<(), String> {
        self.call(Method::Analyze, profile.clone())
    }

    pub fn chat(&mut self, text: &str) -> Result<(), String> {
        self.call(Method::Chat, json!(text))
    }

    pub fn new_chat(&mut self) -> Result<(), String> {
        self.call(Method::NewChat, Value::Null)
    }

    pub fn reset(&mut self) -> Result<(), String> {
        self.call(Method::Reset, Value::Null)
    }

    pub fn close(mut self) {
        let _ = self.socket.close(None);
        let _ = self.socket.flush();
    }
}

/// A random id in the shape the app accepts.
pub fn random_workspace() -> String {
    use std::hash::{BuildHasher, RandomState};
    let random = |n: u32| RandomState::new().hash_one(n);
    let hex = format!("{:016x}{:016x}", random(1), random(2));
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

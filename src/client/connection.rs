//! The WebSocket to the crew's Durable Object. It reconnects on its own.
use futures_channel::oneshot;
use leptos::prelude::*;
use serde_json::Value;
use shared::protocol::{Call, Method, ServerMessage};
use shared::types::AgentState;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;
use wasm_bindgen::prelude::*;
use web_sys::{CloseEvent, MessageEvent, WebSocket};

type Reply = Result<(), String>;

#[derive(Clone)]
pub struct Connection {
    url: Rc<str>,
    socket: Rc<RefCell<Option<WebSocket>>>,
    pending: Rc<RefCell<HashMap<String, oneshot::Sender<Reply>>>>,
    next_id: Rc<Cell<u32>>,
    retries: Rc<Cell<u32>>,
    state: RwSignal<Option<AgentState>>,
    pub connected: RwSignal<bool>,
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = crypto, js_name = randomUUID)]
    fn random_uuid() -> String;
}

/// A random id kept in the browser. It is what keeps one coach's crews private.
fn workspace_id() -> String {
    let storage = window().local_storage().ok().flatten();
    if let Some(id) = storage.as_ref().and_then(|s| s.get_item("workspace").ok().flatten()) {
        return id;
    }
    let id = random_uuid();
    if let Some(storage) = storage {
        let _ = storage.set_item("workspace", &id);
    }
    id
}

impl Connection {
    pub fn open(state: RwSignal<Option<AgentState>>) -> Self {
        let location = window().location();
        let secure = location.protocol().is_ok_and(|p| p == "https:");
        let url = format!(
            "{}://{}/agents/rigging-agent/{}",
            if secure { "wss" } else { "ws" },
            location.host().unwrap_or_default(),
            workspace_id()
        );
        let connection = Connection {
            url: url.into(),
            socket: Rc::default(),
            pending: Rc::default(),
            next_id: Rc::default(),
            retries: Rc::default(),
            state,
            connected: RwSignal::new(false),
        };
        connection.connect();
        connection
    }

    fn connect(&self) {
        let Ok(socket) = WebSocket::new(&self.url) else { return self.reconnect_later() };

        let this = self.clone();
        let opened = Closure::<dyn FnMut()>::new(move || {
            this.retries.set(0);
            this.connected.set(true);
        });
        socket.set_onopen(Some(opened.as_ref().unchecked_ref()));
        opened.forget();

        let this = self.clone();
        let received = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let Some(text) = event.data().as_string() else { return };
            match serde_json::from_str::<ServerMessage>(&text) {
                Ok(ServerMessage::State { state }) => this.state.set(Some(*state)),
                Ok(ServerMessage::Reply { id, success, error }) => {
                    if let Some(waiting) = this.pending.borrow_mut().remove(&id) {
                        let _ = waiting.send(ServerMessage::outcome(success, error));
                    }
                }
                Ok(ServerMessage::Other) => {}
                Err(error) => leptos::logging::error!("unreadable message: {error}"),
            }
        });
        socket.set_onmessage(Some(received.as_ref().unchecked_ref()));
        received.forget();

        let this = self.clone();
        let closed = Closure::<dyn FnMut(CloseEvent)>::new(move |_| {
            this.connected.set(false);
            // Dropping the senders fails every call that was still waiting.
            this.pending.borrow_mut().clear();
            this.reconnect_later();
        });
        socket.set_onclose(Some(closed.as_ref().unchecked_ref()));
        closed.forget();

        *self.socket.borrow_mut() = Some(socket);
    }

    fn reconnect_later(&self) {
        let retries = self.retries.get();
        self.retries.set(retries + 1);
        let this = self.clone();
        set_timeout(move || this.connect(), Duration::from_millis(500 * (1 << retries.min(4))));
    }

    /// Sends the call now and returns a future that resolves when the object has answered.
    pub fn call(&self, method: Method, args: Value) -> impl Future<Output = Reply> + use<> {
        let lost = || "Connection lost. Try again.".to_string();
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        let (sender, receiver) = oneshot::channel();
        let text = serde_json::to_string(&Call::new(id, method, args)).unwrap_or_default();
        // A closed socket accepts a message and drops it, so only an open one counts.
        if self
            .socket
            .borrow()
            .as_ref()
            .is_some_and(|s| s.ready_state() == WebSocket::OPEN && s.send_with_str(&text).is_ok())
        {
            self.pending.borrow_mut().insert(id.to_string(), sender);
        }
        async move { receiver.await.unwrap_or_else(|_| Err(lost())) }
    }
}

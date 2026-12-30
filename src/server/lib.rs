//! The Worker: routing, the crew's Durable Object, and the steps the Workflow calls.
#![cfg(target_arch = "wasm32")]

mod agent;
mod bindings;
mod workflow;

use worker::{Context, Env, Request, Response, Result, event};

const ROUTE: &str = "/agents/rigging-agent/";

/// Only unguessable workspace ids are accepted; the id is what keeps one coach's crews private.
fn is_workspace_id(name: &str) -> bool {
    name.len() == 36
        && name.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
}

#[event(fetch)]
async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = request.path();
    let Some(name) = path.strip_prefix(ROUTE).filter(|name| is_workspace_id(name)) else {
        return Response::error("Not found", 404);
    };
    // The object only takes the browser's WebSocket from outside; its other routes are for the Workflow.
    if request.headers().get("Upgrade")?.is_none_or(|v| !v.eq_ignore_ascii_case("websocket")) {
        return Response::error("Not found", 404);
    }
    env.durable_object("RiggingAgent")?.id_from_name(name)?.get_stub()?.fetch_with_request(request).await
}

use crate::connection::Connection;
use crate::form::crew_form;
use leptos::prelude::*;
use serde_json::{Value, json};
use shared::protocol::Method;
use shared::sources::SourceId;
use shared::types::*;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;

fn source_link(id: SourceId) -> impl IntoView {
    let s = id.source();
    view! { <a href=s.url target="_blank" rel="noreferrer">{s.author}": "{s.title}</a> }
}

fn sources() -> impl IntoView {
    view! {
        <footer>
            <h2>"Sources"</h2>
            <p class="muted">
                "The rigging numbers rest on the work below, restated in our own words. These publishers have not reviewed or endorsed this app. Anything marked “app assumption” is this app's own choice."
            </p>
            <ul>
                {SourceId::ALL.iter().map(|&id| view! { <li>{source_link(id)}". "{id.source().used_for}"."</li> }).collect_view()}
            </ul>
        </footer>
    }
}

fn plus(n: f64) -> String {
    if n > 0.0 { format!("+{n}") } else { n.to_string() }
}

fn result(rec: Recommendation, explanation: Option<String>, scull: bool) -> impl IntoView {
    let t = rec.targets;
    let name = move |setting: Setting| match setting {
        Setting::Spread => {
            if scull {
                "Span"
            } else {
                "Spread"
            }
        }
        Setting::Inboard => "Inboard",
        Setting::Length => "Oar length",
        Setting::Height => "Height",
        Setting::Pitch => "Pitch",
    };
    let target = |label: &'static str, value: String| view! { <div><dt>{label}</dt><dd>{value}</dd></div> };
    let changes = (!rec.changes.is_empty()).then(|| {
        let rows = rec
            .changes
            .iter()
            .map(|row| {
                view! {
                    <tr>
                        <td>{name(row.setting)}</td>
                        <td>{row.current.to_string()}</td>
                        <td>{row.target.to_string()}</td>
                        <td>{plus(row.delta)}</td>
                    </tr>
                }
            })
            .collect_view();
        view! {
            <table>
                <thead><tr><th>"Change in this order"</th><th>"Now"</th><th>"Target"</th><th>"Difference"</th></tr></thead>
                <tbody>{rows}</tbody>
            </table>
        }
    });
    let adjustments = (!rec.adjustments.is_empty()).then(|| {
        let items = rec
            .adjustments
            .into_iter()
            .map(|a| {
                let links = a
                    .sources
                    .unwrap_or_default()
                    .into_iter()
                    .map(|id| view! { <span class="source">{source_link(id)}</span> })
                    .collect_view();
                view! { <li>{a.reason}": "{a.effect}" "<span class="tag">{a.basis.word()}</span>{links}</li> }
            })
            .collect_view();
        view! { <h3>"Why it differs from the baseline"</h3><ul>{items}</ul> }
    });
    let warnings = (!rec.warnings.is_empty()).then(|| {
        view! { <ul class="warnings">{rec.warnings.into_iter().map(|w| view! { <li>{w}</li> }).collect_view()}</ul> }
    });

    view! {
        <section>
            <h2>"Recommendation"</h2>
            <dl>
                {target(name(Setting::Spread), format!("{} cm", t.spread))}
                {target("Inboard", format!("{} cm", t.inboard))}
                {target("Oar length", format!("{} cm", t.length))}
                {target("Height", format!("{} cm", t.height))}
                {target("Pitch", t.pitch)}
            </dl>
            <p class="muted">
                {format!(
                    "Pitch can stay anywhere from 2 to 7° unless blade depth is a problem. Outboard {} cm, gearing {}. Crew {} W against a {} W reference.",
                    rec.outboard, rec.gearing, rec.crew_watts, rec.reference_watts,
                )}
            </p>
            <p class="muted">
                "Starting numbers from "{source_link(if scull { SourceId::NolteScull } else { SourceId::NolteSweep })}"."
            </p>
            {changes}
            {rec.load_change_pct.map(|pct| view! { <p>{format!("Load compared with now: {}%", plus(pct))}</p> })}
            {adjustments}
            {warnings}
            {explanation.filter(|e| !e.is_empty()).map(|e| view! { <h3>"Coach's explanation"</h3><p class="pre">{e}</p> })}
        </section>
    }
}

/// The date and time as the browser would write it.
fn local_time(iso: &str) -> String {
    let date = js_sys::Date::new(&JsValue::from_str(iso));
    String::from(date.to_locale_string("default", &JsValue::UNDEFINED))
}

#[component]
pub fn App() -> impl IntoView {
    let state = RwSignal::new(None::<AgentState>);
    let connection = StoredValue::new_local(Connection::open(state));
    let connected = connection.with_value(|c| c.connected);
    let error = RwSignal::new(String::new());
    let draft = RwSignal::new(String::new());
    let sending = RwSignal::new(false);
    let form_key = RwSignal::new(0u32);

    let call = move |method: Method, args: Value| {
        error.set(String::new());
        let reply = connection.with_value(|c| c.call(method, args));
        async move { reply.await.map_err(|e| error.set(e)).is_ok() }
    };

    // Each memo changes only when its own part of the state does, so typing is not interrupted.
    let has_state = Memo::new(move |_| state.with(Option::is_some));
    let run_id = Memo::new(move |_| state.with(|s| s.as_ref().and_then(|s| s.run_id.clone())));
    let status = Memo::new(move |_| state.with(|s| s.as_ref().map(|s| (s.status, s.step.clone())).unwrap_or_default()));
    let shown = Memo::new(move |_| {
        state.with(|s| {
            let s = s.as_ref()?;
            let scull = s.profile.as_ref()?.boat.is_scull();
            Some((s.recommendation.clone()?, s.explanation.clone(), scull))
        })
    });
    let messages = Memo::new(move |_| state.with(|s| s.as_ref().map(|s| s.messages.clone()).unwrap_or_default()));
    let history = Memo::new(move |_| state.with(|s| s.as_ref().map(|s| s.history.clone()).unwrap_or_default()));
    let busy = move || !connected.get() || status.get().0 == Status::Running;

    // A new run or an erase replaces the form's elements, so its fields start again from the saved profile.
    // (Updating the old elements in place would leave fields the coach had touched showing old values.)
    let form = move || {
        view! {
            <For each=move || [(form_key.get(), run_id.get())] key=Clone::clone let:_key>
                {crew_form(
                    state.with_untracked(|s| s.as_ref().and_then(|s| s.profile.clone())),
                    busy,
                    move |p| {
                        let done = call(Method::Analyze, p);
                        spawn_local(async move {
                            done.await;
                        });
                    },
                )}
            </For>
        }
    };

    let erase = move |_| {
        if !window().confirm_with_message("Erase this crew, its chat and its history?").unwrap_or(false) {
            return;
        }
        let done = call(Method::Reset, Value::Null);
        spawn_local(async move {
            if done.await {
                form_key.update(|k| *k += 1);
            }
        });
    };

    let send = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let text = draft.get_untracked();
        if text.trim().is_empty() {
            return;
        }
        sending.set(true);
        let done = call(Method::Chat, json!(text));
        spawn_local(async move {
            if done.await {
                draft.set(String::new());
            }
            sending.set(false);
        });
    };

    let columns = move || {
        has_state.get().then(|| {
            view! {
                <div class="columns">
                    <div>
                        {form}
                        <button class="link" on:click=erase>"Erase memory"</button>
                    </div>
                    <div>
                        {move || {
                            let (status, step) = status.get();
                            match status {
                                Status::Running => Some(view! { <p role="status">{format!("{step}…")}</p> }.into_any()),
                                Status::Error => Some(view! { <p class="error">{step}</p> }.into_any()),
                                Status::Idle => None,
                            }
                        }}
                        {move || shown.get().map(|(rec, explanation, scull)| result(rec, explanation, scull))}
                        <section>
                            <h2>"Ask or update"</h2>
                            <p class="muted">"Try “The load felt heavy today” or “Why is the inboard 114?”"</p>
                            <div class="chat" aria-live="polite">
                                <For each=move || messages.get() key=|m| m.id.clone() let:m>
                                    <p class=if m.role == Role::User { "pre user" } else { "pre assistant" }>{m.text}</p>
                                </For>
                            </div>
                            <form class="send" on:submit=send>
                                <input
                                    aria-label="Message"
                                    maxlength="1000"
                                    prop:value=move || draft.get()
                                    on:input=move |e| draft.set(event_target_value(&e))
                                />
                                <button disabled=move || busy() || sending.get()>
                                    {move || if sending.get() { "Thinking…" } else { "Send" }}
                                </button>
                            </form>
                        </section>
                        {move || {
                            let history = history.get();
                            (!history.is_empty()).then(|| {
                                let items = history
                                    .into_iter()
                                    .map(|h| {
                                        view! {
                                            <li>
                                                {format!(
                                                    "{}: {} ({}) spread {}, inboard {}, length {}",
                                                    local_time(&h.at), h.crew_name, h.boat.word(), h.spread, h.inboard, h.length,
                                                )}
                                            </li>
                                        }
                                    })
                                    .collect_view();
                                view! { <section><h2>"History"</h2><ul>{items}</ul></section> }
                            })
                        }}
                    </div>
                </div>
            }
        })
    };

    view! {
        <main>
            <header>
                <h1>"Rigging Advisor"</h1>
                <p class="muted">"Starting numbers for your crew. Test on the water and change one thing at a time."</p>
            </header>
            {move || (!connected.get()).then(|| view! { <p class="muted">"Connecting…"</p> })}
            {move || {
                let error = error.get();
                (!error.is_empty()).then(|| view! { <p class="error" role="alert">{error}</p> })
            }}
            {columns}
            {sources()}
        </main>
    }
}

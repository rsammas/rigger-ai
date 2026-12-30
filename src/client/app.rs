use crate::account::{self, Session};
use crate::connection::Connection;
use crate::form::crew_form;
use leptos::prelude::*;
use serde_json::{Value, json};
use shared::code;
use shared::protocol::Method;
use shared::sources::SourceId;
use shared::types::*;
use wasm_bindgen::prelude::*;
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

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["navigator", "clipboard"], js_name = writeText)]
    fn write_clipboard(text: &str) -> Result<js_sys::Promise, JsValue>;
}

/// The sign-in form, or the coach's own page once signed in.
#[component]
pub fn App() -> impl IntoView {
    // None until the server has said whether this browser is signed in.
    let session = RwSignal::new(None::<Option<Session>>);
    let error = RwSignal::new(String::new());
    spawn_local(async move {
        match account::me().await {
            Ok(found) => session.set(Some(found)),
            Err(problem) => error.set(problem),
        }
    });

    view! {
        <main>
            <header>
                <h1>"Rigging Advisor"</h1>
                <p class="muted">"Starting numbers for your crew. Test on the water and change one thing at a time."</p>
            </header>
            {move || match session.get() {
                None => {
                    let error = error.get();
                    Some(view! { <p class="muted">{if error.is_empty() { "Loading…".to_string() } else { error }}</p> }.into_any())
                }
                Some(None) => Some(sign_in(session).into_any()),
                Some(Some(signed_in)) => Some(view! { <Workspace session=signed_in/> }.into_any()),
            }}
            {sources()}
        </main>
    }
}

fn sign_in(session: RwSignal<Option<Option<Session>>>) -> impl IntoView {
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let sending = RwSignal::new(false);
    let go = move |new: bool| {
        error.set(String::new());
        sending.set(true);
        spawn_local(async move {
            match account::enter(new, username.get_untracked(), password.get_untracked()).await {
                Ok(signed_in) => session.set(Some(Some(signed_in))),
                Err(problem) => {
                    error.set(problem);
                    sending.set(false);
                }
            }
        });
    };

    view! {
        <section class="sign-in">
            <h2>"Sign in"</h2>
            <p class="muted">
                "Your crews are kept under your account. New here? Pick a username and password, then choose Create account. A crew you already set up in this browser moves into it. Passwords cannot be reset, so keep yours safe."
            </p>
            <form on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                go(false);
            }>
                <label>
                    "Username"
                    <input
                        autocomplete="username"
                        required
                        minlength="3"
                        maxlength="32"
                        on:input=move |e| username.set(event_target_value(&e))
                    />
                </label>
                <label>
                    "Password (8 characters or more)"
                    <input
                        type="password"
                        autocomplete="current-password"
                        required
                        minlength="8"
                        maxlength="128"
                        on:input=move |e| password.set(event_target_value(&e))
                    />
                </label>
                <button disabled=move || sending.get()>"Sign in"</button>
                <button type="button" disabled=move || sending.get() on:click=move |_| go(true)>"Create account"</button>
            </form>
            {move || {
                let error = error.get();
                (!error.is_empty()).then(|| view! { <p class="error" role="alert">{error}</p> })
            }}
        </section>
    }
}

#[component]
fn Workspace(session: Session) -> impl IntoView {
    let state = RwSignal::new(None::<AgentState>);
    let connection = StoredValue::new_local(Connection::open(state, &session.workspace));
    let username = session.username;
    let sign_out = move |_| {
        spawn_local(async move {
            account::sign_out().await;
            let _ = window().location().reload();
        });
    };
    let connected = connection.with_value(|c| c.connected);
    let error = RwSignal::new(String::new());
    let draft = RwSignal::new(String::new());
    let sending = RwSignal::new(false);
    let form_key = RwSignal::new(0u32);
    let pasted = RwSignal::new(String::new());
    let copied = RwSignal::new(false);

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
    // Only a finished run's numbers belong to the saved profile.
    let targets = Signal::derive(move || {
        state.with(|s| {
            let s = s.as_ref().filter(|s| s.status == Status::Idle)?;
            s.recommendation.as_ref().map(|r| r.targets.clone())
        })
    });
    let crew_code = Memo::new(move |_| state.with(|s| s.as_ref().and_then(|s| s.profile.as_ref()).map(code::encode)));
    Effect::new(move |_| {
        crew_code.track();
        copied.set(false);
    });

    // A new run or an erase replaces the form's elements, so its fields start again from the saved profile.
    // (Updating the old elements in place would leave fields the coach had touched showing old values.)
    let form = move || {
        view! {
            <For each=move || [(form_key.get(), run_id.get())] key=Clone::clone let:_key>
                {crew_form(
                    state.with_untracked(|s| s.as_ref().and_then(|s| s.profile.clone())),
                    targets,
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

    let restore = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let profile = match code::decode(&pasted.get_untracked()) {
            Ok(profile) => profile,
            Err(problem) => return error.set(problem),
        };
        let done = call(Method::Analyze, json!(profile));
        spawn_local(async move {
            if done.await {
                pasted.set(String::new());
                // The form starts again even if the restored crew matches what was typed over.
                form_key.update(|k| *k += 1);
            }
        });
    };

    let copy = move |_| {
        let Some(text) = crew_code.get_untracked() else { return };
        spawn_local(async move {
            let written = match write_clipboard(&text) {
                Ok(promise) => wasm_bindgen_futures::JsFuture::from(promise).await.is_ok(),
                Err(_) => false,
            };
            if written {
                copied.set(true);
            } else {
                error.set("Could not copy. Select the code and copy it by hand.".into());
            }
        });
    };

    let new_chat = move |_| {
        let done = call(Method::NewChat, Value::Null);
        spawn_local(async move {
            done.await;
        });
    };

    let codes = move || {
        view! {
            <section class="code">
                <h2>"Crew code"</h2>
                {move || crew_code.get().map(|text| view! {
                    <p class="muted">
                        "Save this to bring these settings back later. It holds what you last submitted, including the crew name, erg times, weights and notes, so share it with care."
                    </p>
                    <textarea aria-label="Your crew code" readonly=true rows="4" prop:value=text></textarea>
                    <button type="button" on:click=copy>{move || if copied.get() { "Copied" } else { "Copy code" }}</button>
                })}
                <form class="send" on:submit=restore>
                    <input
                        aria-label="Saved crew code"
                        placeholder="Paste a saved crew code"
                        autocomplete="off"
                        prop:value=move || pasted.get()
                        on:input=move |e| pasted.set(event_target_value(&e))
                    />
                    <button disabled=busy>"Restore"</button>
                </form>
            </section>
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
                        {codes()}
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
                            <button
                                type="button"
                                class="link"
                                disabled=move || busy() || sending.get() || messages.with(Vec::is_empty)
                                on:click=new_chat
                            >
                                "New chat (keeps the crew)"
                            </button>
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
            <p class="muted">
                "Signed in as "{username}" · "<button type="button" class="link" on:click=sign_out>"Sign out"</button>
            </p>
            {move || (!connected.get()).then(|| view! { <p class="muted">"Connecting…"</p> })}
            {move || {
                let error = error.get();
                (!error.is_empty()).then(|| view! { <p class="error" role="alert">{error}</p> })
            }}
            {columns}
    }
}

//! The crew form. Its fields start from the saved profile and are read back when submitted.
use leptos::prelude::*;
use serde_json::{Map, Value, json};
use shared::types::{Boat, Profile, Setting, Targets};
use wasm_bindgen::JsCast;
use web_sys::{FormData, HtmlFormElement, HtmlInputElement};

/// `suggested` names the measurements the coach did not enter. They are left out,
/// so a number the app filled in is never treated as a measurement of the boat.
fn to_profile(data: &FormData, suggested: &[&str]) -> Value {
    let text = |name: &str| data.get(name).as_string().unwrap_or_default();
    // A blank number is left out; anything unreadable is sent as text so it is rejected with a message.
    let number = |target: &mut Map<String, Value>, name: &str| {
        let value = text(name);
        if !value.trim().is_empty() {
            let parsed = value.trim().parse::<f64>().ok().filter(|n| n.is_finite());
            target.insert(name.into(), parsed.map_or_else(|| json!(value), |n| json!(n)));
        }
    };
    let mut profile = Map::new();
    for name in [
        "crewName",
        "boat",
        "sex",
        "age",
        "weightClass",
        "level",
        "shellMake",
        "shellModel",
        "riggerType",
        "blade",
        "erg2k",
        "technique",
        "load",
        "stroke",
        "conditions",
        "notes",
    ] {
        profile.insert(name.into(), json!(text(name)));
    }
    for name in ["hullMinKg", "hullMaxKg", "avgWeightKg"] {
        number(&mut profile, name);
    }
    let mut current = Map::new();
    for name in Setting::ALL.map(Setting::word) {
        if !suggested.contains(&name) {
            number(&mut current, name);
        }
    }
    profile.insert("current".into(), Value::Object(current));
    profile.insert("fade".into(), json!(text("fade") == "on"));
    Value::Object(profile)
}

fn choice(
    name: &'static str,
    label: &'static str,
    value: &str,
    options: &[(&'static str, &'static str)],
) -> impl IntoView {
    let options = options
        .iter()
        .map(|&(word, text)| view! { <option value=word selected=word == value>{text}</option> })
        .collect_view();
    view! { <label>{label}<select name=name>{options}</select></label> }
}

fn input(name: &'static str, label: impl IntoView + 'static, value: String) -> impl IntoView {
    view! { <label>{label}<input name=name type="text" value=value /></label> }
}

fn number(name: &'static str, label: impl IntoView + 'static, value: Option<f64>) -> impl IntoView {
    view! { <label>{label}<input name=name type="number" step="any" value=value.map(|n| n.to_string()).unwrap_or_default() /></label> }
}

/// A measurement on the boat. One the coach has left blank shows the app's recommended number,
/// in red, until the coach types over it.
fn measurement(
    setting: Setting,
    label: impl IntoView + 'static,
    own: Option<f64>,
    edited: RwSignal<bool>,
    targets: Signal<Option<Targets>>,
) -> impl IntoView {
    let field = NodeRef::<leptos::html::Input>::new();
    let suggestion = Memo::new(move |_| {
        (own.is_none() && !edited.get()).then(|| targets.with(|t| t.as_ref().map(|t| t.field(setting)))).flatten()
    });
    // The field is only written while the coach has not typed in it, so typing is never overwritten.
    Effect::new(move |_| {
        let value = suggestion.get();
        let Some(input) = field.get() else { return };
        let input: &HtmlInputElement = &input;
        if own.is_none() && !edited.get_untracked() {
            input.set_value(value.as_deref().unwrap_or_default());
        }
    });
    view! {
        <label class:ai=move || suggestion.with(Option::is_some)>
            <span>{label}{move || suggestion.with(Option::is_some).then_some(" (AI)")}</span>
            <input
                node_ref=field
                name=setting.word()
                type="number"
                step="any"
                value=own.map(|n| n.to_string()).unwrap_or_default()
                on:input=move |_| edited.set(true)
            />
        </label>
    }
}

/// `targets` is the recommendation that belongs to `profile`, once there is one.
pub fn crew_form(
    profile: Option<Profile>,
    targets: Signal<Option<Targets>>,
    busy: impl Fn() -> bool + Send + 'static,
    on_submit: impl Fn(Value) + 'static,
) -> impl IntoView {
    let boat = RwSignal::new(profile.as_ref().map_or(Boat::Eight, |p| p.boat));
    let p = profile.as_ref();
    let current = p.map(|p| p.current.clone()).unwrap_or_default();
    let text = |f: fn(&Profile) -> &String| p.map(|p| f(p).clone()).unwrap_or_default();

    // Numbers for one kind of boat mean nothing for another, so they go away if the boat is changed.
    let saved_boat = p.map(|p| p.boat);
    let targets = Signal::derive(move || targets.get().filter(|_| saved_boat == Some(boat.get())));
    let edited = Setting::ALL.map(|_| RwSignal::new(false));
    let own = Setting::ALL.map(|s| current.get(s));
    let [spread, inboard, length, height, pitch] = edited;

    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let form = event.current_target().and_then(|t| t.dyn_into::<HtmlFormElement>().ok());
        if let Some(data) = form.and_then(|f| FormData::new_with_form(&f).ok()) {
            let suggested: Vec<&str> = Setting::ALL
                .iter()
                .zip(own.iter().zip(edited))
                .filter(|(_, (own, edited))| own.is_none() && !edited.get_untracked())
                .map(|(setting, _)| setting.word())
                .collect();
            on_submit(to_profile(&data, &suggested));
        }
    };

    view! {
        <form on:submit=submit>
            <fieldset>
                <legend>"Crew"</legend>
                <label>"Crew name"<input name="crewName" type="text" required=true value=text(|p| &p.crew_name) /></label>
                <label>
                    "Boat"
                    <select name="boat" on:change=move |e| {
                        let chosen = event_target_value(&e);
                        if let Some(b) = Boat::ALL.iter().find(|b| b.word() == chosen) {
                            boat.set(*b);
                        }
                    }>
                        {Boat::ALL
                            .iter()
                            .map(|b| view! { <option value=b.word() selected=*b == boat.get_untracked()>{b.word()}</option> })
                            .collect_view()}
                    </select>
                </label>
                {choice("sex", "Crew", p.map_or("men", |p| p.sex.word()), &[("men", "Men"), ("women", "Women")])}
                {choice("age", "Age group", p.map_or("open", |p| p.age.word()), &[("junior", "Junior"), ("open", "Open / collegiate"), ("masters", "Masters")])}
                {choice("weightClass", "Weight class", p.map_or("heavy", |p| p.weight_class.word()), &[("heavy", "Openweight"), ("light", "Lightweight")])}
                {choice("level", "Level", p.map_or("club", |p| p.level.word()), &[("club", "Club"), ("national", "National"), ("international", "International")])}
            </fieldset>
            <fieldset>
                <legend>"Equipment"</legend>
                <label>"Shell make"<input name="shellMake" type="text" placeholder="Vespoli" value=text(|p| &p.shell_make) /></label>
                {input("shellModel", "Shell model", text(|p| &p.shell_model))}
                {number("hullMinKg", "Hull min crew weight (kg)", p.and_then(|p| p.hull_min_kg))}
                {number("hullMaxKg", "Hull max crew weight (kg)", p.and_then(|p| p.hull_max_kg))}
                {choice("riggerType", "Rigger", p.map_or("unknown", |p| p.rigger_type.word()), &[("wing-bow", "Wing, bow-mounted"), ("wing-stern", "Wing, stern-mounted"), ("side-mounted", "Side-mounted"), ("unknown", "Not sure")])}
                {choice("blade", "Blade", p.map_or("smoothie", |p| p.blade.word()), &[("comp", "Comp"), ("smoothie", "Smoothie / Big Blade"), ("fat", "Fat blade")])}
            </fieldset>
            <fieldset>
                <legend>"Current rigging (cm, optional)"</legend>
                {measurement(Setting::Spread, move || if boat.get().is_scull() { "Span" } else { "Spread" }, current.spread, spread, targets)}
                {measurement(Setting::Inboard, "Inboard", current.inboard, inboard, targets)}
                {measurement(Setting::Length, "Oar length", current.length, length, targets)}
                {measurement(Setting::Height, "Height", current.height, height, targets)}
                {measurement(Setting::Pitch, "Pitch (degrees)", current.pitch, pitch, targets)}
                {move || targets.with(Option::is_some).then(|| view! {
                    <p class="wide ai-note">
                        "Red (AI) numbers were added by the app from its rigging rules. They are not measurements of your boat, and they are not saved as yours unless you type over them."
                    </p>
                })}
            </fieldset>
            <fieldset>
                <legend>"Strength and what you see"</legend>
                <label>"2k erg (average, or per seat)"<input name="erg2k" type="text" required=true placeholder="6:25 or 6:20, 6:28" value=text(|p| &p.erg2k) /></label>
                {number("avgWeightKg", "Average weight (kg)", p.and_then(|p| p.avg_weight_kg))}
                {choice("technique", "Technique", p.map_or("solid", |p| p.technique.word()), &[("novice", "Novice"), ("developing", "Developing"), ("solid", "Solid"), ("advanced", "Advanced")])}
                {choice("load", "Load feels", p.map_or("ok", |p| p.load.word()), &[("heavy", "Heavy"), ("ok", "About right"), ("light", "Light / slipping")])}
                {choice("stroke", "Stroke length", p.map_or("ok", |p| p.stroke.word()), &[("short", "Cannot reach full length"), ("ok", "Fine"), ("long", "Too long to rate up")])}
                {choice("conditions", "Conditions", p.map_or("neutral", |p| p.conditions.word()), &[("neutral", "Neutral"), ("headwind", "Headwind"), ("tailwind", "Tailwind")])}
                <label class="check">
                    <input name="fade" type="checkbox" checked=p.is_some_and(|p| p.fade) />" Fades late in race pieces"
                </label>
                <label class="wide">
                    "Notes"
                    <textarea name="notes" maxlength="500">{text(|p| &p.notes)}</textarea>
                </label>
            </fieldset>
            <button disabled=busy>"Recommend rigging"</button>
        </form>
    }
}

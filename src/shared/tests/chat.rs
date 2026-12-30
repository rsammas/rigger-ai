//! What a chat message leads to once a crew has been analysed.
use serde_json::{Value, json};
use shared::llm::{Llm, Report, read_report};
use shared::rules::recommend;
use shared::types::{Load, Profile, parse_profile};

struct Fake(Result<Value, String>);

impl Llm for Fake {
    async fn run(&self, _model: &str, _input: Value) -> Result<Value, String> {
        self.0.clone().map(|response| json!({ "response": response }))
    }
}

fn crew() -> Profile {
    parse_profile(&json!({
        "crewName": "Varsity", "boat": "8+", "sex": "men", "age": "open", "weightClass": "heavy", "level": "club",
        "riggerType": "wing-bow", "blade": "smoothie", "erg2k": "6:30", "technique": "solid", "load": "ok",
        "stroke": "ok", "fade": false, "conditions": "neutral", "current": {},
    }))
    .expect("a valid crew")
}

fn run(model: Result<Value, String>, message: &str, profile: &Profile) -> (Report, Option<String>) {
    let rec = recommend(profile);
    pollster::block_on(read_report(&Fake(model), message, profile, Some(&rec)))
}

#[test]
fn a_new_report_reruns_with_the_changed_profile() {
    let (report, failure) = run(Ok(json!({})), "The load felt heavy today", &crew());
    let Report::Rerun { profile, note } = report else { panic!("{report:?}") };
    assert_eq!(profile.load, Load::Heavy);
    assert_eq!(note, "Noted load = heavy. Recalculating.");
    assert_eq!(failure, None);
}

#[test]
fn a_repeated_report_is_answered_without_the_model_writing_it() {
    let mut profile = crew();
    profile.load = Load::Heavy;
    let (report, _) = run(Ok(json!({})), "It still feels heavy", &profile);
    let Report::Reply { text } = report else { panic!("{report:?}") };
    assert!(text.starts_with("Load is already recorded as heavy"));
}

#[test]
fn a_question_is_left_to_the_model() {
    let (report, _) = run(Ok(json!({})), "What should I watch for?", &crew());
    assert!(matches!(report, Report::Answer));
}

#[test]
fn a_model_failure_is_returned_and_plain_reports_still_count() {
    let (report, failure) = run(Err("down".into()), "The load felt heavy today", &crew());
    assert!(matches!(report, Report::Rerun { .. }));
    assert_eq!(failure.as_deref(), Some("down"));
}

#[test]
fn the_result_is_what_the_agent_expects() {
    let value = serde_json::to_value(Report::Answer).expect("serializes");
    assert_eq!(value, json!({ "action": "answer" }));
}

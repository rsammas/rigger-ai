//! A state saved by the earlier TypeScript version, captured from it with a made-up crew.
use serde_json::Value;
use shared::types::{AgentState, parse_profile};

const SAVED: &str = include_str!("fixtures/legacy_state.json");

#[test]
fn a_saved_crew_loads_and_is_written_back_unchanged() {
    let state: AgentState = serde_json::from_str(SAVED).expect("the saved state loads");
    let before: Value = serde_json::from_str(SAVED).unwrap();
    assert_eq!(serde_json::to_value(&state).unwrap(), before);
    assert!(parse_profile(&before["profile"]).is_ok());
}

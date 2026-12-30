#![allow(dead_code)]
use serde_json::{Value, json};
use shared::rules::recommend;
use shared::types::{Profile, Recommendation, parse_profile};

pub fn input() -> Value {
    json!({
        "crewName": "Test", "boat": "8+", "sex": "men", "age": "open", "weightClass": "heavy", "level": "club",
        "riggerType": "unknown", "blade": "smoothie", "erg2k": "6:30", "technique": "solid", "load": "ok",
        "stroke": "ok", "fade": false, "conditions": "neutral",
    })
}

/// The base crew with some fields replaced.
pub fn crew(over: Value) -> Profile {
    let mut value = input();
    for (key, field) in over.as_object().expect("an object") {
        value[key.as_str()] = field.clone();
    }
    parse_profile(&value).expect("a valid crew")
}

pub fn make(over: Value) -> Recommendation {
    recommend(&crew(over))
}

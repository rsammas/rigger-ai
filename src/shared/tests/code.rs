use serde_json::{Value, json};
use shared::code::{decode, encode};
use shared::rules::recommend;
use shared::types::{Profile, Setting, parse_profile};

fn crew(extra: Value) -> Profile {
    let mut value = json!({
        "crewName": "Varsity", "boat": "8+", "sex": "men", "age": "open", "weightClass": "heavy", "level": "club",
        "riggerType": "wing-bow", "blade": "smoothie", "erg2k": "6:30", "technique": "solid", "load": "ok",
        "stroke": "ok", "fade": false, "conditions": "neutral",
    });
    for (key, field) in extra.as_object().unwrap() {
        value[key] = field.clone();
    }
    parse_profile(&value).unwrap()
}

#[test]
fn a_code_brings_back_the_same_crew() {
    let bare = crew(json!({}));
    let full = crew(json!({
        "crewName": "Åse’s \"quad\" 🚣", "boat": "4x", "shellMake": "Vespoli", "shellModel": "T", "hullMinKg": 70,
        "hullMaxKg": 85.5, "avgWeightKg": 78.4, "erg2k": "6:20, 6:28.5", "fade": true, "notes": "  two\nlines  ",
        "current": { "spread": 160, "inboard": 88, "length": 289, "height": 17.5, "pitch": 4 },
    }));
    let partial = crew(json!({ "current": { "length": 376 } }));
    let longest = crew(json!({ "notes": "\u{1}".repeat(500), "crewName": "é".repeat(60) }));
    for profile in [bare, full, partial, longest] {
        assert_eq!(decode(&encode(&profile)).unwrap(), profile);
    }
}

#[test]
fn blank_measurements_stay_blank() {
    let restored = decode(&encode(&crew(json!({ "current": { "spread": 85 } })))).unwrap();
    assert_eq!(restored.current.spread, Some(85.0));
    assert!(Setting::ALL[1..].iter().all(|&s| restored.current.get(s).is_none()));
}

/// A code a coach saved must keep working. If this fails, the format changed: give it a new prefix instead.
#[test]
fn a_saved_code_is_still_read() {
    let saved = "RIG1.WyJWYXJzaXR5IiwiOCsiLCJtZW4iLCJvcGVuIiwiaGVhdnkiLCJjbHViIiwiIiwiIixudWxsLG51bGwsIndpbmctYm93Iiwic21vb3RoaWUiLCI2OjMwIixudWxsLCJzb2xpZCIsIm9rIiwib2siLGZhbHNlLCJuZXV0cmFsIiwiIiw4NSxudWxsLG51bGwsbnVsbCxudWxsXQ.95292b66";
    assert_eq!(encode(&crew(json!({ "current": { "spread": 85 } }))), saved);
    assert_eq!(decode(saved).unwrap().crew_name, "Varsity");
}

#[test]
fn line_breaks_from_copying_are_ignored() {
    let code = encode(&crew(json!({})));
    let wrapped = format!("  {}\n {}\r\n", &code[..30], &code[30..]);
    assert_eq!(decode(&wrapped).unwrap(), decode(&code).unwrap());
}

#[test]
fn damaged_codes_are_refused_with_a_message() {
    let code = encode(&crew(json!({})));
    let mut typo = code.clone().into_bytes();
    typo[20] = if typo[20] == b'A' { b'B' } else { b'A' };
    let huge = "A".repeat(20_000);
    for bad in [
        "hello",
        "RIG1.",
        "RIG1..",
        "RIG1.!!!!.00000000",
        &code[..code.len() - 3],
        &String::from_utf8(typo).unwrap(),
        &huge,
    ] {
        assert!(decode(bad).unwrap_err().contains("incomplete or mistyped"), "{bad}");
    }
    assert_eq!(decode(" \n ").unwrap_err(), "Paste a crew code first.");
}

#[test]
fn filled_numbers_come_from_the_rules() {
    let rec = recommend(&crew(json!({})));
    let filled = Setting::ALL.map(|s| rec.targets.field(s));
    assert_eq!(filled, ["84", "114", "374", "19", "4"]);
}

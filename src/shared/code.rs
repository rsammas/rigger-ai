//! The crew code: everything the coach entered about a crew, as one line of text to keep and paste back.
//! Nothing is stored on the server for it. It is encoded, not encrypted.
use crate::types::{Profile, Setting, parse_profile};
use serde_json::{Map, Value};

const PREFIX: &str = "RIG1.";
/// Far longer than the fullest crew can produce.
const MAX_CODE: usize = 8000;
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The order the values are written in. Codes already saved depend on it: never change it.
/// A new field needs a new prefix, and the old one must still be read.
const FIELDS: [&str; 20] = [
    "crewName",
    "boat",
    "sex",
    "age",
    "weightClass",
    "level",
    "shellMake",
    "shellModel",
    "hullMinKg",
    "hullMaxKg",
    "riggerType",
    "blade",
    "erg2k",
    "avgWeightKg",
    "technique",
    "load",
    "stroke",
    "fade",
    "conditions",
    "notes",
];

const DAMAGED: &str = "That crew code is incomplete or mistyped. Copy the whole code and paste it again.";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for chunk in text.as_bytes().chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= (ALPHABET.iter().position(|a| a == c)? as u32) << (18 - 6 * i);
        }
        out.extend((0..chunk.len() - 1).map(|i| (n >> (16 - 8 * i)) as u8));
    }
    Some(out)
}

/// FNV-1a. It catches typing and copying mistakes; it is not a signature.
fn checksum(text: &str) -> String {
    let hash = text.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    format!("{hash:08x}")
}

pub fn encode(profile: &Profile) -> String {
    let fields = serde_json::to_value(profile).unwrap_or_default();
    let mut values: Vec<Value> = FIELDS.iter().map(|key| fields[*key].clone()).collect();
    // The measurements on the boat come last, in the order of `Setting::ALL`.
    values.extend(Setting::ALL.iter().map(|s| fields["current"][s.word()].clone()));
    let body = base64(Value::Array(values).to_string().as_bytes());
    format!("{PREFIX}{body}.{}", checksum(&body))
}

/// Reads a pasted code. Spaces and line breaks picked up on the way are ignored.
pub fn decode(code: &str) -> Result<Profile, String> {
    if code.len() > MAX_CODE {
        return Err(DAMAGED.into());
    }
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.is_empty() {
        return Err("Paste a crew code first.".into());
    }
    let (body, sum) = code.strip_prefix(PREFIX).and_then(|rest| rest.split_once('.')).ok_or(DAMAGED)?;
    if checksum(body) != sum {
        return Err(DAMAGED.into());
    }
    let values: Vec<Value> = unbase64(body).and_then(|bytes| serde_json::from_slice(&bytes).ok()).ok_or(DAMAGED)?;
    if values.len() != FIELDS.len() + Setting::ALL.len() {
        return Err(DAMAGED.into());
    }
    let mut values = values.into_iter();
    let mut profile = Map::new();
    let mut current = Map::new();
    for key in FIELDS {
        if let Some(value) = values.next().filter(|v| !v.is_null()) {
            profile.insert(key.into(), value);
        }
    }
    for setting in Setting::ALL {
        if let Some(value) = values.next().filter(|v| !v.is_null()) {
            current.insert(setting.word().into(), value);
        }
    }
    profile.insert("current".into(), Value::Object(current));
    // A code is typed input like any other, so it passes the same checks as the form.
    parse_profile(&Value::Object(profile))
        .map_err(|problems| format!("That crew code has values the app cannot use: {problems}"))
}

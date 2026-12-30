//! Reads wrangler.jsonc. Only whole-line comments are used in it.
use serde_json::Value;

pub fn parse(jsonc: &str) -> Result<Value, serde_json::Error> {
    let json: Vec<&str> = jsonc.lines().filter(|line| !line.trim_start().starts_with("//")).collect();
    serde_json::from_str(&json.join("\n"))
}

/// The settings Wrangler would use for an environment: its own values over the top-level ones.
pub fn environment(config: &Value, name: Option<&str>) -> Value {
    let mut out = config.clone();
    let chosen = name.and_then(|name| config["env"][name].as_object().cloned());
    if let Some(map) = out.as_object_mut() {
        map.remove("env");
        map.extend(chosen.into_iter().flatten());
    }
    out
}

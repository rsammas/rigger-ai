use serde_json::Value;
use tools::wrangler::{environment, parse};

fn raw() -> Value {
    parse(&std::fs::read_to_string(tools::root().join("wrangler.jsonc")).unwrap()).unwrap()
}

fn bindings(c: &Value) -> Vec<String> {
    let list = |pointer: &str, name: &str| -> Vec<String> {
        let items = c.pointer(pointer).and_then(Value::as_array).into_iter().flatten();
        items.map(|b| format!("{}:{}", b[name], b["class_name"])).collect()
    };
    let mut all = vec![c["ai"]["binding"].to_string()];
    all.extend(list("/durable_objects/bindings", "name"));
    all.extend(list("/workflows", "binding"));
    all
}

#[test]
fn staging_has_the_same_bindings_as_production() {
    // Bindings are not inherited, so each must be written out again under staging.
    for key in ["ai", "durable_objects", "workflows"] {
        assert!(raw()["env"]["staging"].get(key).is_some(), "staging lacks {key}");
    }
    assert_eq!(bindings(&environment(&raw(), Some("staging"))), bindings(&environment(&raw(), None)));
}

#[test]
fn staging_never_shares_a_worker_or_workflow_name_with_production() {
    let (production, staging) = (environment(&raw(), None), environment(&raw(), Some("staging")));
    assert_ne!(staging["name"], production["name"]);
    let live: Vec<&Value> = production["workflows"].as_array().unwrap().iter().map(|w| &w["name"]).collect();
    for workflow in staging["workflows"].as_array().unwrap() {
        assert!(!live.contains(&&workflow["name"]));
    }
    // A script_name would point staging at another Worker's Durable Object data.
    for binding in staging["durable_objects"]["bindings"].as_array().unwrap() {
        assert!(binding.get("script_name").is_none());
    }
}

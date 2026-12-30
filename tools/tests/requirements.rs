//! The Cloudflare assignment this app answers needs these parts. A feature must not remove any of them.
//! How they behave is covered by the end-to-end test.
use serde_json::Value;
use shared::llm::MODEL;

fn read(file: &str) -> String {
    std::fs::read_to_string(tools::root().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

fn wrangler() -> Value {
    tools::wrangler::parse(&read("wrangler.jsonc")).unwrap()
}

fn filled(value: &Value) -> bool {
    value.as_array().is_some_and(|a| !a.is_empty())
}

#[test]
fn an_llm_a_model_on_workers_ai() {
    assert_eq!(wrangler()["ai"]["binding"], "AI");
    assert!(MODEL.starts_with("@cf/"));
}

#[test]
fn workflow_and_coordination_a_workflow_and_a_durable_object() {
    assert!(filled(&wrangler()["workflows"]));
    assert!(filled(&wrangler()["durable_objects"]["bindings"]));
    assert!(read("src/server/workflow.ts").contains("extends AgentWorkflow"));
}

#[test]
fn user_input_by_chat() {
    assert!(read("src/client/app.rs").contains("Method::Chat"));
    assert!(read("src/server/agent.ts").contains("async chat("));
}

#[test]
fn memory_or_state() {
    let migrations = wrangler()["migrations"].clone();
    assert!(migrations.as_array().unwrap().iter().any(|m| filled(&m["new_sqlite_classes"])));
    assert!(read("src/server/agent.ts").contains("this.setState("));
}

#[test]
fn built_on_the_cloudflare_agents_sdk() {
    let package: Value = serde_json::from_str(&read("package.json")).unwrap();
    assert!(package["dependencies"]["agents"].is_string());
    assert!(read("src/server/agent.ts").contains("extends Agent<"));
}

#[test]
fn prompt_history() {
    assert!(tools::root().join("PROMPTS.md").exists());
}

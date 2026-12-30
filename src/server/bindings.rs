//! The bindings workers-rs does not wrap the way this app needs them. They are called through their
//! JavaScript methods, so a test can stand a service binding in for Workers AI.
use serde_json::Value;
use shared::llm::Llm;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use worker::Env;

#[wasm_bindgen]
extern "C" {
    pub type AiBinding;

    #[wasm_bindgen(method, catch)]
    fn run(this: &AiBinding, model: &str, input: JsValue) -> Result<js_sys::Promise, JsValue>;

    pub type WorkflowBinding;

    #[wasm_bindgen(method, catch)]
    fn create(this: &WorkflowBinding, options: JsValue) -> Result<js_sys::Promise, JsValue>;

    #[wasm_bindgen(js_namespace = crypto, js_name = randomUUID)]
    pub fn random_uuid() -> String;
}

fn binding<T: JsCast>(env: &Env, name: &str) -> Result<T, String> {
    let value = js_sys::Reflect::get(env, &name.into()).map_err(describe)?;
    if value.is_undefined() {
        return Err(format!("Binding {name} is missing"));
    }
    Ok(value.unchecked_into())
}

pub fn ai(env: &Env) -> Result<AiBinding, String> {
    binding(env, "AI")
}

pub fn workflow(env: &Env) -> Result<WorkflowBinding, String> {
    binding(env, "RIGGING_WORKFLOW")
}

fn describe(error: JsValue) -> String {
    match error.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => format!("{error:?}"),
    }
}

/// Plain JavaScript objects, as the bindings expect.
fn to_js(value: &Value) -> Result<JsValue, String> {
    js_sys::JSON::parse(&value.to_string()).map_err(describe)
}

async fn resolve(promise: Result<js_sys::Promise, JsValue>) -> Result<JsValue, String> {
    JsFuture::from(promise.map_err(describe)?).await.map_err(describe)
}

impl Llm for AiBinding {
    async fn run(&self, model: &str, input: Value) -> Result<Value, String> {
        let out = resolve(AiBinding::run(self, model, to_js(&input)?)).await?;
        let text = js_sys::JSON::stringify(&out).map_err(describe)?;
        serde_json::from_str(&String::from(text)).map_err(|e| e.to_string())
    }
}

impl WorkflowBinding {
    pub async fn start(&self, id: &str, params: Value) -> Result<(), String> {
        let options = serde_json::json!({ "id": id, "params": params });
        resolve(self.create(to_js(&options)?)).await.map(|_| ())
    }
}

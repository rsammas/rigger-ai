//! Fetching the web page the way a browser would.
use std::time::Duration;

fn get(url: &str) -> Result<(String, Vec<u8>), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    let kind = response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    Ok((kind, response.body_mut().read_to_vec().map_err(|e| e.to_string())?))
}

/// The page loads, and the WebAssembly and script it names are really there.
pub fn check(base: &str) -> Result<(), String> {
    let base = base.trim_end_matches('/');
    let (_, html) = get(&format!("{base}/"))?;
    let html = String::from_utf8_lossy(&html);
    if !html.contains("Rigging Advisor") {
        return Err("the page does not say Rigging Advisor".into());
    }
    let asset = regex::Regex::new(r#"["'](/client-[^"']+\.(?:js|wasm))["']"#).expect("a fixed pattern");
    let mut kinds = Vec::new();
    for found in asset.captures_iter(&html) {
        let (kind, _) = get(&format!("{base}{}", &found[1]))?;
        kinds.push(kind);
    }
    // A missing file is answered with the page itself, so look at what came back.
    for wanted in ["javascript", "application/wasm"] {
        if !kinds.iter().any(|k| k.contains(wanted)) {
            return Err(format!("the page's {wanted} file is not served"));
        }
    }
    Ok(())
}

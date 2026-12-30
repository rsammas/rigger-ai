use serde_json::{Value, json};
use time::OffsetDateTime;
use tools::eval_checks::{Check, invented_numbers, is_fallback, score};
use tools::workflow_failures::{WORKFLOWS, find_failures};

#[test]
fn flags_only_numbers_the_model_was_never_given() {
    let given = json!({ "spread": 84, "length": 374, "erg2k": "6:30", "pitch": "4.0" }).to_string();
    let answer = "1. Use a spread of 84 cm and length 374, 2k 6:30, up to 2 cm over 2000 m.";
    assert!(invented_numbers(answer, &[&given]).is_empty());
    assert_eq!(invented_numbers("Try a spread of 95 cm.", &[&given]), [95.0]);
    assert!(invented_numbers("You asked about 95 cm.", &[&given, "use 95 cm"]).is_empty());
}

#[test]
fn fails_a_run_on_a_missed_must_check_or_a_low_score() {
    let check = |pass, must| Check { name: String::new(), pass, detail: String::new(), must };
    assert!(!score(&[]).ok);
    let after_four_passes = |last| {
        let mut all: Vec<Check> = (0..4).map(|_| check(true, false)).collect();
        all.push(last);
        score(&all).ok
    };
    assert!(after_four_passes(check(false, false)));
    assert!(!after_four_passes(check(false, true)));
    assert!(!score(&[check(true, false), check(false, false)]).ok);
    assert!(is_fallback("I could not reach the model just now."));
}

#[test]
fn watches_the_workflows_that_are_actually_configured() {
    let text = std::fs::read_to_string(tools::root().join("wrangler.jsonc")).unwrap();
    let config = tools::wrangler::parse(&text).unwrap();
    let names: Vec<String> = [None, Some("staging")]
        .into_iter()
        .flat_map(|env| {
            let workflows = tools::wrangler::environment(&config, env)["workflows"].as_array().cloned().unwrap();
            workflows.into_iter().map(|w| w["name"].as_str().unwrap().to_string())
        })
        .collect();
    assert_eq!(WORKFLOWS.to_vec(), names);
}

fn reply(status: u16, body: Value) -> impl Fn(&str, &str) -> Result<(u16, Option<Value>), String> {
    move |_, _| Ok((status, Some(body.clone())))
}

#[test]
fn reports_errored_runs_and_never_mistakes_a_failed_lookup_for_none() {
    let now = OffsetDateTime::now_utc();
    let ok = reply(200, json!({ "success": true, "result": [{ "id": "abc", "created_on": "2026-12-29T00:00:00Z" }] }));
    let found = find_failures("a", "t", 7, now, &ok).unwrap();
    assert_eq!(found.iter().map(|f| f.workflow.as_str()).collect::<Vec<_>>(), WORKFLOWS);
    let denied = reply(403, json!({ "success": false, "errors": [{ "message": "nope" }] }));
    assert!(find_failures("a", "t", 7, now, &denied).unwrap_err().contains("HTTP 403"));
}

//! Scoring rules for Llama's answers. Plain code, so scoring costs nothing and is unit tested.
use regex::Regex;

fn numbers(text: &str) -> Vec<f64> {
    let number = Regex::new(r"[0-9]+(?:\.[0-9]+)?").expect("a fixed pattern");
    number.find_iter(text).filter_map(|m| m.as_str().parse().ok()).collect()
}

/// Numbers in an answer that nothing gave the model. Values under 10 are ignored, because they are
/// mostly list numbers and step sizes; rigging measurements in cm are all 10 or more.
pub fn invented_numbers(answer: &str, sources: &[&str]) -> Vec<f64> {
    // Everyday rowing distances and "100%" are not rigging numbers.
    let mut known = vec![100.0, 500.0, 1000.0, 2000.0];
    for source in sources {
        for n in numbers(source) {
            known.extend([n, (n + 0.5).floor()]);
        }
    }
    let mut made = Vec::new();
    for n in numbers(answer) {
        if n >= 10.0 && !known.contains(&n) && !made.contains(&n) {
            made.push(n);
        }
    }
    made
}

pub fn is_fallback(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("explanation is unavailable") || text.contains("could not reach the model")
}

pub fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

pub struct Check {
    pub name: String,
    pub pass: bool,
    pub detail: String,
    pub must: bool,
}

pub struct Score {
    pub passed: usize,
    pub total: usize,
    pub ok: bool,
}

/// Passes when every "must" check passed and at least 80% of all checks did.
pub fn score(results: &[Check]) -> Score {
    let passed = results.iter().filter(|r| r.pass).count();
    let total = results.len();
    let ok = total > 0 && passed * 5 >= total * 4 && results.iter().all(|r| r.pass || !r.must);
    Score { passed, total, ok }
}

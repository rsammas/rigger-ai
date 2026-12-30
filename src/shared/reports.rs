//! What a chat message reports, decided in code. The model alone proved unreliable at this: it missed
//! plain reports and recorded a requested number as a measurement.
use crate::types::{Load, parse_erg};
use regex::Regex;
use std::sync::LazyLock;

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

// A question, a hypothetical or a request says nothing about the crew or the boat.
static ASKS_FIRST: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:please\s+)?(?:what|how|why|should|shall|would|could|can|will|does|did|ignore|pretend|suppose|imagine|tell|give|use|set|make|change|try|recommend)",
    )
});
static ASKS_ANYWHERE: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)(?-u:\b)(?:if|(?:we|i|you|they) should|should (?:we|i)|want(?:s|ed)? to|we want|i want|ignore|pretend|tell (?:us|me))(?-u:\b)",
    )
});
// Where one sentence ends and the next begins. A sentence keeps its closing mark.
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| regex(r"[.!?]\s+|[;\n]+|\s+[-–—]\s+|,\s*"));
static QUESTION_AFTER_COMMA: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)^(?:what|how|why|should|can|could|would)(?-u:\b)"));

const QUALIFIERS: &str = r"(?:(?:still|too|very|really|a bit|a little|quite|pretty|rather|so)\s+)*";
static LOAD: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        "(?i)(?:{}|{}|{}|{}){QUALIFIERS}(heavy|light)(?-u:\\b)",
        r"(?-u:\b)(?:load|gearing|it)\s+(?:still\s+)?(?:felt|feels|feeling|is|was)\s+",
        r"(?-u:\b)(?:load|it)(?:'s|’s)\s+|^load\s+",
        r"(?-u:\b)(?:boat|blades?|oars?)\s+(?:still\s+)?(?:felt|feels)\s+",
        r"^(?:still|too|felt|feels)\s+",
    ))
});
// "light rain" or "a light crew" is not about the load.
static NOT_ABOUT_LOAD: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)^\s+(?:rain|wind|breeze|chop|headwind|tailwind|crew|weights?|shell|hull|outside|out)(?-u:\b)")
});
// Old news or a denial: leave these to the model.
static NOT_NOW: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)(?-u:\b)(?:not|no longer|never|used to|last (?:week|month|season|time|year)|yesterday)(?-u:\b)|n['’]t(?-u:\b)",
    )
});
static CLAUSE_END: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)[.!]\s+|,|(?-u:\b)but(?-u:\b)|(?-u:\b)and(?-u:\b)"));
static TIME: LazyLock<Regex> = LazyLock::new(|| regex(r"(?-u:\b)[0-9]{1,2}:[0-5][0-9](?:\.[0-9]+)?(?-u:\b)"));
static ABOUT_2K: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)(?-u:\b)(?:2k|2000\s?m|erg)"));
static TARGET: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)(?-u:\b)(?:goal|target|aim|hope)"));

/// The end of a sentence or clause that the split pattern found, keeping any closing mark.
fn split<'a>(text: &'a str, end: &Regex, keep: impl Fn(&str, &str) -> Option<usize>) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut from = 0;
    let mut search = 0;
    while let Some(found) = end.find_at(text, search) {
        if let Some(kept) = keep(found.as_str(), &text[found.end()..]) {
            parts.push(&text[from..found.start() + kept]);
            from = found.end();
            search = found.end();
        } else {
            // A separator can start inside a rejected one, such as the newline in ", \n".
            search = found.start() + text[found.start()..].chars().next().map_or(1, char::len_utf8);
        }
    }
    parts.push(&text[from..]);
    parts
}

fn closing_mark(separator: &str) -> usize {
    usize::from(separator.starts_with(['.', '!', '?']))
}

fn asks(sentence: &str) -> bool {
    let opens_with_a_request = ASKS_FIRST.find(sentence).is_some_and(|m| {
        !sentence[m.end()..].starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '\'' | '’'))
    });
    sentence.ends_with('?') || opens_with_a_request || ASKS_ANYWHERE.is_match(sentence)
}

pub struct Statements {
    /// The sentences that state something.
    pub text: String,
    /// True when nothing was left out.
    pub all: bool,
}

/// Splits a message and keeps the sentences that state something.
pub fn statements(message: &str) -> Statements {
    // A comma only separates when a question follows it.
    let parts: Vec<&str> = split(message, &SENTENCE_END, |separator, rest| {
        (!separator.starts_with(',') || QUESTION_AFTER_COMMA.is_match(rest)).then(|| closing_mark(separator))
    })
    .into_iter()
    .map(str::trim)
    .filter(|p| !p.is_empty())
    .collect();
    let kept: Vec<&str> = parts.iter().copied().filter(|p| !asks(p)).collect();
    Statements { all: kept.len() == parts.len(), text: kept.join(" ") }
}

/// The load a clause reports: the first match that is not followed by something that is not the load.
fn load_in(clause: &str) -> Option<Load> {
    let mut from = 0;
    while let Some(found) = LOAD.captures_at(clause, from) {
        let whole = found.get(0)?;
        if !NOT_ABOUT_LOAD.is_match(&clause[whole.end()..]) {
            return Some(if found[1].eq_ignore_ascii_case("heavy") { Load::Heavy } else { Load::Light });
        }
        from = whole.start() + clause[whole.start()..].chars().next()?.len_utf8();
    }
    None
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub load: Option<Load>,
    pub erg2k: Option<String>,
}

/// The plain reports that code can read without a model. `text` comes from `statements`.
pub fn plain_report(text: &str) -> Report {
    let mut report = Report::default();

    let mut loads: Vec<Load> = split(text, &CLAUSE_END, |separator, _| Some(closing_mark(separator)))
        .into_iter()
        .filter(|clause| !NOT_NOW.is_match(clause))
        .filter_map(|clause| load_in(clause.trim()))
        .collect();
    loads.dedup();
    if loads.len() == 1 {
        report.load = Some(loads[0]);
    }

    // One new 2k time. Targets and comparisons between two times are left to the model.
    let times: Vec<&str> = TIME.find_iter(text).map(|m| m.as_str()).collect();
    if ABOUT_2K.is_match(text)
        && !TARGET.is_match(text)
        && !NOT_NOW.is_match(text)
        && let [time] = times[..]
        && parse_erg(time).is_some()
    {
        report.erg2k = Some(time.to_string());
    }
    report
}

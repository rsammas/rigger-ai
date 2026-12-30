//! Moves feature documents between the development/ folders and records every decision.
//! The rules for deciding and building are in development/PROCESS.md.
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const STATES: [&str; 4] = ["submissions", "processing", "deployed", "declined"];

/// Every one of these must pass before a feature can be marked deployed.
pub const GATE: [&str; 6] =
    ["npm run typecheck", "npm test", "npm run build", "npm run test:e2e", "npm audit", "cargo audit"];

pub type Result<T> = std::result::Result<T, String>;

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// Like `Path::exists`, but a link counts even when it points nowhere.
fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(found) => Ok(Some(found)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(path)(e)),
    }
}

fn exists(path: &Path) -> Result<bool> {
    Ok(metadata(path)?.is_some())
}

fn breaks_lines(c: char) -> bool {
    c.is_control() || c == '\u{2028}' || c == '\u{2029}'
}

/// Why a name cannot be used as a document, or None if it can.
pub fn name_problem(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some("give a file name")
    } else if name.contains(['/', '\\']) {
        Some("use the file name only, without folders")
    } else if name.starts_with(['.', '-']) {
        Some("the name cannot start with '.' or '-'")
    } else if name.chars().any(breaks_lines) {
        Some("the name contains control characters")
    } else if name.len() > 200 {
        Some("the name is too long")
    } else {
        None
    }
}

/// A path under development/, refusing symlinks so nothing can be read or written outside it.
fn path(root: &Path, parts: &[&str]) -> Result<PathBuf> {
    let mut current = root.to_path_buf();
    for part in std::iter::once(&"development").chain(parts) {
        current.push(part);
        if metadata(&current)?.is_some_and(|m| m.is_symlink()) {
            return Err(format!("{} is a symbolic link; remove it", current.display()));
        }
    }
    Ok(current)
}

fn document_path(root: &Path, state: &str, name: &str) -> Result<PathBuf> {
    if let Some(problem) = name_problem(name) {
        return Err(if name.is_empty() {
            "Give the file name of the document".into()
        } else {
            format!("{name:?}: {problem}")
        });
    }
    let file = path(root, &[state, name])?;
    if metadata(&file)?.is_some_and(|m| !m.is_file()) {
        return Err(format!("{state}/{name} is not a regular file"));
    }
    Ok(file)
}

fn record_path(root: &Path, name: &str) -> Result<PathBuf> {
    path(root, &["records", &format!("{name}.md")])
}

fn hash(file: &Path) -> Result<String> {
    let bytes = fs::read(file).map_err(io(file))?;
    Ok(Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect())
}

/// Text made safe to put on one line, so it cannot forge a record or control a terminal.
pub fn one_line(text: &str) -> String {
    let spaced: Vec<&str> = text.split(breaks_lines).filter(|part| !part.is_empty()).collect();
    let joined = spaced.join(" ");
    let edge = if text.starts_with(breaks_lines) { " " } else { "" };
    format!("{edge}{joined}").trim().chars().take(2000).collect()
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub date: String,
    pub action: String,
    fields: HashMap<String, String>,
}

impl Entry {
    pub fn get(&self, field: &str) -> Option<&str> {
        self.fields.get(field).map(String::as_str)
    }
}

pub fn history(root: &Path, name: &str) -> Result<Vec<Entry>> {
    let file = record_path(root, name)?;
    if !file.exists() {
        return Ok(Vec::new());
    }
    let heading = Regex::new(r"^## ([0-9]{4}-[0-9]{2}-[0-9]{2}) ([a-z-]+)\s*$").expect("a fixed pattern");
    let field = Regex::new(r"^- ([a-z0-9]+): (.*?)\s*$").expect("a fixed pattern");
    let mut entries: Vec<Entry> = Vec::new();
    for line in fs::read_to_string(&file).map_err(io(&file))?.split('\n') {
        if let Some(found) = heading.captures(line) {
            entries.push(Entry { date: found[1].into(), action: found[2].into(), fields: HashMap::new() });
        }
        if let (Some(found), Some(entry)) = (field.captures(line), entries.last_mut()) {
            entry.fields.insert(found[1].into(), found[2].into());
        }
    }
    Ok(entries)
}

fn record(root: &Path, name: &str, action: &str, fields: &[(&str, &str)]) -> Result<()> {
    let file = record_path(root, name)?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(io(folder))?;
    }
    let title = if file.exists() { String::new() } else { format!("# {name}\n") };
    let lines: String = fields.iter().map(|(key, value)| format!("- {key}: {}\n", one_line(value))).collect();
    let today = time::OffsetDateTime::now_utc().date();
    let mut out = fs::OpenOptions::new().append(true).create(true).open(&file).map_err(io(&file))?;
    write!(out, "{title}\n## {today} {action}\n{lines}").map_err(io(&file))
}

// Git drops a folder once it is empty, so a missing one just holds nothing.
fn names(root: &Path, state: &str) -> Result<Vec<String>> {
    let folder = path(root, &[state])?;
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for item in fs::read_dir(&folder).map_err(io(&folder))? {
        let name = item.map_err(io(&folder))?.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// True while the owner has overruled a decline and it has not been acted on yet.
fn overridden(root: &Path, name: &str, sha256: &str) -> Result<bool> {
    let entries = history(root, name)?;
    let Some(last) = entries.iter().rev().find(|e| e.action != "started") else { return Ok(false) };
    // Putting an unchanged declined document back into submissions/ is also an override.
    Ok(last.action == "override-requested" || (last.action == "declined" && last.get("sha256") == Some(sha256)))
}

fn submission_note(root: &Path, name: &str) -> Result<String> {
    if let Some(problem) = name_problem(name) {
        return Ok(format!("cannot be processed: {problem}"));
    }
    let file = path(root, &["submissions"])?.join(name);
    if !metadata(&file)?.is_some_and(|m| m.is_file()) {
        return Ok("cannot be processed: not a regular file".into());
    }
    if exists(&path(root, &["deployed", name])?)? {
        return Ok("cannot be processed: a deployed feature has this name, so rename it".into());
    }
    if exists(&path(root, &["processing", name])?)? {
        return Ok("waiting: a document with this name is still in processing".into());
    }
    if overridden(root, name, &hash(&file)?)? {
        return Ok("OWNER OVERRIDE: add this feature".into());
    }
    Ok(if history(root, name)?.is_empty() { "new" } else { "resubmitted with changes: decide again" }.into())
}

pub struct Row {
    pub state: &'static str,
    pub name: String,
    pub note: String,
}

pub fn list(root: &Path) -> Result<Vec<Row>> {
    let mut rows = Vec::new();
    for state in STATES {
        for name in names(root, state)? {
            let note = if state == "submissions" {
                submission_note(root, &name)?
            } else {
                history(root, &name)?.pop().map_or_else(|| "no record".into(), |e| e.action)
            };
            rows.push(Row { state, name, note });
        }
    }
    Ok(rows)
}

/// Problems with the folders, such as a file moved by hand. An empty list means all is well.
pub fn check(root: &Path) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let mut seen: HashMap<String, &str> = HashMap::new();
    path(root, &["records"])?;
    for state in STATES {
        for name in names(root, state)? {
            if metadata(&path(root, &[state])?.join(&name))?.is_some_and(|m| m.is_symlink()) {
                problems.push(format!("{state}/{name} is a symbolic link"));
                continue;
            }
            if state == "submissions" {
                continue;
            }
            let allowed: &[&str] = match state {
                "processing" => &["started", "removal-requested"],
                "deployed" => &["deployed"],
                _ => &["declined"],
            };
            let mut inspect = || -> Result<()> {
                let file = document_path(root, state, &name)?;
                match history(root, &name)?.pop() {
                    Some(last) if allowed.contains(&last.action.as_str()) => {
                        if state != "processing" && last.get("sha256") != Some(&hash(&file)?) {
                            problems.push(format!(
                                "{state}/{name} was edited after the decision; put changes in a new document in submissions/"
                            ));
                        }
                    }
                    _ => problems.push(format!(
                        "{state}/{name}: its record does not say it belongs here; move it with the submissions tool"
                    )),
                }
                if let Some(other) = seen.insert(name.clone(), state) {
                    problems.push(format!("{name} is in both {other}/ and {state}/"));
                }
                Ok(())
            };
            if let Err(error) = inspect() {
                problems.push(error);
            }
        }
    }
    Ok(problems)
}

fn move_document(root: &Path, name: &str, from: &str, to: &str) -> Result<()> {
    let source = document_path(root, from, name)?;
    let target = document_path(root, to, name)?;
    if !exists(&source)? {
        return Err(format!("{from}/{name} does not exist"));
    }
    if exists(&target)? {
        return Err(format!("{to}/{name} already exists"));
    }
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder).map_err(io(folder))?;
    }
    fs::rename(&source, &target).map_err(io(&source))
}

pub fn start(root: &Path, name: &str) -> Result<()> {
    let source = document_path(root, "submissions", name)?;
    if !exists(&source)? {
        return Err(format!("submissions/{name} does not exist"));
    }
    if exists(&document_path(root, "deployed", name)?)? {
        return Err(format!("deployed/{name} already exists; rename the new document"));
    }
    if exists(&document_path(root, "processing", name)?)? {
        return Err(format!("processing/{name} already exists"));
    }
    let sha256 = hash(&source)?;
    let mut fields = vec![("sha256", sha256.as_str())];
    if overridden(root, name, &sha256)? {
        fields.push(("override", "add"));
    }
    // A declined copy from an earlier round is replaced; git history and the record keep it.
    let declined = document_path(root, "declined", name)?;
    if exists(&declined)? {
        fs::remove_file(&declined).map_err(io(&declined))?;
    }
    move_document(root, name, "submissions", "processing")?;
    record(root, name, "started", &fields)
}

pub fn run_gate(root: &Path) -> Result<()> {
    for command in GATE {
        println!("\n> {command}");
        let mut words = command.split(' ');
        let program = words.next().unwrap_or_default();
        let passed = Command::new(program).args(words).current_dir(root).status().is_ok_and(|s| s.success());
        if !passed {
            return Err(format!("Not deployed: \"{command}\" failed. Fix it and try again."));
        }
    }
    Ok(())
}

pub fn deploy(
    root: &Path,
    name: &str,
    summary: &str,
    security: &str,
    gate: impl Fn(&Path) -> Result<()>,
) -> Result<()> {
    if one_line(summary).is_empty() {
        return Err("--summary is required: what was added".into());
    }
    if one_line(security).is_empty() {
        return Err("--security is required: what the security review covered and what it found".into());
    }
    let file = document_path(root, "processing", name)?;
    if !exists(&file)? {
        return Err(format!("processing/{name} does not exist"));
    }
    let started = history(root, name)?.pop();
    let Some(started) = started.as_ref().filter(|e| e.action == "started") else {
        let last = started.map_or_else(|| "none".into(), |e| e.action);
        return Err(format!("{name} is not being built (last record: {last})"));
    };
    if started.get("sha256") != Some(&hash(&file)?) {
        return Err(format!(
            "processing/{name} changed since work started. Move it back to submissions/ and start again."
        ));
    }
    // The assignment requires prompt history, so every feature has to be in it.
    if !fs::read_to_string(root.join("PROMPTS.md")).is_ok_and(|prompts| prompts.contains(name)) {
        return Err(format!("Add an entry to PROMPTS.md that names \"{name}\" and the prompts used to build it."));
    }
    gate(root)?;
    let sha256 = hash(&file)?;
    move_document(root, name, "processing", "deployed")?;
    let checks = GATE.join(", ");
    record(
        root,
        name,
        "deployed",
        &[("sha256", &sha256), ("summary", summary), ("security", security), ("checks", &checks)],
    )
}

pub fn decline(root: &Path, name: &str, reason: &str, owner: bool) -> Result<()> {
    if one_line(reason).is_empty() {
        return Err("--reason is required".into());
    }
    let file = document_path(root, "processing", name)?;
    if !exists(&file)? {
        return Err(format!("processing/{name} does not exist; run start first"));
    }
    if history(root, name)?.pop().is_some_and(|e| e.get("override") == Some("add")) && !owner {
        return Err(
            "The owner overrode a decline for this one. Only decline it with --owner, when the owner says to.".into()
        );
    }
    let sha256 = hash(&file)?;
    move_document(root, name, "processing", "declined")?;
    record(root, name, "declined", &[("sha256", &sha256), ("reason", reason)])
}

/// The owner wants a declined feature added after all.
pub fn override_decline(root: &Path, name: &str) -> Result<()> {
    let file = document_path(root, "declined", name)?;
    if !exists(&file)? {
        return Err(format!("declined/{name} does not exist"));
    }
    let sha256 = hash(&file)?;
    move_document(root, name, "declined", "submissions")?;
    record(root, name, "override-requested", &[("sha256", &sha256)])
}

/// The owner wants a deployed feature taken out. Remove the code, then decline it.
pub fn remove(root: &Path, name: &str, reason: &str) -> Result<()> {
    if one_line(reason).is_empty() {
        return Err("--reason is required".into());
    }
    move_document(root, name, "deployed", "processing")?;
    record(root, name, "removal-requested", &[("reason", reason)])
}

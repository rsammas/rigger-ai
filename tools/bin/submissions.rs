//! Usage: npm run submissions -- <list|check|start|deploy|decline|override|remove> ["file name"] [options]
use std::collections::HashMap;
use std::process::ExitCode;
use tools::submissions::*;

const COMMANDS: &str = "Commands: list, check, start, deploy, decline, override, remove";

fn run(args: Vec<String>) -> Result<()> {
    let mut words = Vec::new();
    let mut options: HashMap<String, String> = HashMap::new();
    let mut owner = false;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let Some(option) = arg.strip_prefix("--") else {
            words.push(arg);
            continue;
        };
        let (key, inline) = match option.split_once('=') {
            Some((key, value)) => (key, Some(value.to_string())),
            None => (option, None),
        };
        match key {
            "owner" if inline.is_none() => owner = true,
            "summary" | "security" | "reason" => {
                let value = inline.or_else(|| args.next()).ok_or(format!("--{key} needs a value"))?;
                options.insert(key.to_string(), value);
            }
            _ => return Err(format!("Unknown option --{key}")),
        }
    }
    if words.len() > 2 {
        return Err("Put quotes around a file name that has spaces".into());
    }
    let command = words.first().map_or("", String::as_str);
    let name = words.get(1).map_or("", String::as_str);
    let option = |key: &str| options.get(key).map_or("", String::as_str);
    let root = tools::root();

    match command {
        "list" => {
            let rows = list(&root)?;
            if rows.is_empty() {
                println!("No documents.");
            }
            for row in rows {
                println!("{}/{}  [{}]", row.state, one_line(&row.name), row.note);
            }
            Ok(())
        }
        "check" => {
            let problems = check(&root)?;
            // File names come from whoever added the file, so strip terminal control characters.
            if !problems.is_empty() {
                return Err(problems.iter().map(|p| one_line(p)).collect::<Vec<_>>().join("\n"));
            }
            println!("The development folders are consistent.");
            Ok(())
        }
        "start" => start(&root, name),
        "deploy" => deploy(&root, name, option("summary"), option("security"), run_gate),
        "decline" => decline(&root, name, option("reason"), owner),
        "override" => override_decline(&root, name),
        "remove" => remove(&root, name, option("reason")),
        _ => Err(COMMANDS.into()),
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

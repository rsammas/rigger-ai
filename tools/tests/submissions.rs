use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tools::submissions::*;

const NAME: &str = "My feature idea.md";
const THING: &str = "Please add a thing";

struct Repo(TempDir);

impl Repo {
    fn new() -> Self {
        let repo = Repo(tempfile::tempdir().unwrap());
        for dir in STATES.iter().chain(&["records"]) {
            fs::create_dir_all(repo.root().join("development").join(dir)).unwrap();
        }
        fs::write(repo.root().join("PROMPTS.md"), format!("Built from \"{NAME}\"")).unwrap();
        repo
    }
    /// A repository where work on the document has started.
    fn begin() -> Self {
        let repo = Repo::new();
        repo.submit(THING);
        start(repo.root(), NAME).unwrap();
        repo
    }
    fn root(&self) -> &Path {
        self.0.path()
    }
    fn at(&self, state: &str) -> PathBuf {
        self.root().join("development").join(state).join(NAME)
    }
    fn submit(&self, text: &str) {
        fs::write(self.at("submissions"), text).unwrap();
    }
    fn note(&self) -> String {
        list(self.root()).unwrap().into_iter().find(|r| r.state == "submissions").unwrap().note
    }
    fn places(&self) -> Vec<&'static str> {
        list(self.root()).unwrap().into_iter().map(|r| r.state).collect()
    }
    fn actions(&self) -> Vec<String> {
        history(self.root(), NAME).unwrap().into_iter().map(|e| e.action).collect()
    }
    fn deploy(&self) -> Result<()> {
        deploy(self.root(), NAME, "Added it", "Reviewed the diff; no findings", |_| Ok(()))
    }
    fn problems(&self) -> Vec<String> {
        check(self.root()).unwrap()
    }
}

#[test]
fn the_folders_in_this_repository_are_consistent() {
    assert_eq!(check(&tools::root()).unwrap(), Vec::<String>::new());
}

#[test]
fn moves_a_document_from_submissions_through_processing_to_deployed() {
    let repo = Repo::new();
    repo.submit(THING);
    assert_eq!(repo.note(), "new");
    start(repo.root(), NAME).unwrap();
    assert_eq!(repo.places(), ["processing"]);
    repo.deploy().unwrap();
    assert_eq!(repo.places(), ["deployed"]);
    assert_eq!(repo.actions(), ["started", "deployed"]);
    assert!(repo.problems().is_empty());
}

#[test]
fn keeps_a_document_in_processing_when_a_check_fails() {
    let repo = Repo::begin();
    let error = deploy(repo.root(), NAME, "Added it", "Reviewed", |_| Err("tests failed".into())).unwrap_err();
    assert!(error.contains("tests failed"));
    assert_eq!(repo.places(), ["processing"]);
    assert_eq!(repo.actions().last().unwrap(), "started");
}

#[test]
fn requires_the_feature_to_be_in_the_prompt_history() {
    let repo = Repo::begin();
    fs::write(repo.root().join("PROMPTS.md"), "nothing about it").unwrap();
    assert!(repo.deploy().unwrap_err().contains("PROMPTS.md"));
    assert_eq!(repo.places(), ["processing"]);
}

#[test]
fn requires_a_summary_a_security_review_and_a_reason() {
    let repo = Repo::begin();
    let pass = |_: &Path| Ok(());
    assert!(deploy(repo.root(), NAME, "Added it", " ", pass).unwrap_err().contains("--security"));
    assert!(deploy(repo.root(), NAME, "", "Reviewed", pass).unwrap_err().contains("--summary"));
    assert!(decline(repo.root(), NAME, "", false).unwrap_err().contains("--reason"));
}

#[test]
fn does_not_deploy_a_document_that_changed_during_the_work() {
    let repo = Repo::begin();
    fs::write(repo.at("processing"), "Something else").unwrap();
    assert!(repo.deploy().unwrap_err().contains("changed since work started"));
}

#[test]
fn treats_an_override_as_an_instruction_to_add() {
    for by_command in [true, false] {
        let repo = Repo::begin();
        decline(repo.root(), NAME, "Not useful", false).unwrap();
        if by_command {
            override_decline(repo.root(), NAME).unwrap();
        } else {
            fs::rename(repo.at("declined"), repo.at("submissions")).unwrap();
        }
        assert_eq!(repo.note(), "OWNER OVERRIDE: add this feature");
        start(repo.root(), NAME).unwrap();
        assert!(decline(repo.root(), NAME, "Still no", false).unwrap_err().contains("--owner"));
        repo.deploy().unwrap();
        assert!(repo.problems().is_empty());
    }
}

#[test]
fn decides_again_when_a_declined_document_comes_back_changed() {
    let repo = Repo::begin();
    decline(repo.root(), NAME, "Too vague", false).unwrap();
    repo.submit("Please add a thing, with these details");
    assert_eq!(repo.note(), "resubmitted with changes: decide again");
    start(repo.root(), NAME).unwrap();
    assert_eq!(repo.places(), ["processing"]);
    assert!(repo.problems().is_empty());
}

#[test]
fn lets_the_owner_have_a_deployed_feature_removed() {
    let repo = Repo::begin();
    repo.deploy().unwrap();
    remove(repo.root(), NAME, "Owner does not want it").unwrap();
    assert!(repo.deploy().unwrap_err().contains("not being built"));
    decline(repo.root(), NAME, "Removed at the owner's request", false).unwrap();
    assert_eq!(repo.places(), ["declined"]);
    assert!(repo.problems().is_empty());
}

#[test]
fn copes_with_empty_folders_that_git_has_dropped() {
    let repo = Repo::new();
    repo.submit(THING);
    for dir in ["processing", "deployed", "declined", "records"] {
        fs::remove_dir_all(repo.root().join("development").join(dir)).unwrap();
    }
    assert!(repo.problems().is_empty());
    start(repo.root(), NAME).unwrap();
    decline(repo.root(), NAME, "No", false).unwrap();
    assert_eq!(repo.places(), ["declined"]);
    assert!(repo.problems().is_empty());
}

#[test]
fn does_not_let_a_new_document_overwrite_a_deployed_one() {
    let repo = Repo::begin();
    repo.deploy().unwrap();
    repo.submit("A different idea");
    assert!(repo.note().contains("rename it"));
    assert!(start(repo.root(), NAME).unwrap_err().contains("rename the new document"));
}

#[test]
fn refuses_names_that_leave_the_folders() {
    let repo = Repo::new();
    for name in ["../x.md", "a/b.md", "..", ".hidden", "-x", "a\nb", ""] {
        assert!(start(repo.root(), name).is_err(), "{name:?}");
    }
}

#[test]
fn refuses_symbolic_links() {
    let repo = Repo::new();
    let secret = repo.root().join("secret");
    fs::write(&secret, "secret").unwrap();
    symlink(&secret, repo.at("submissions")).unwrap();
    assert_eq!(repo.note(), "cannot be processed: not a regular file");
    assert!(start(repo.root(), NAME).unwrap_err().contains("symbolic link"));
    assert_eq!(repo.problems().len(), 1);
    fs::remove_file(repo.at("submissions")).unwrap();

    repo.submit(THING);
    symlink(&secret, repo.root().join("development/records").join(format!("{NAME}.md"))).unwrap();
    assert!(start(repo.root(), NAME).unwrap_err().contains("symbolic link"));
    assert_eq!(fs::read_to_string(&secret).unwrap(), "secret");
}

#[test]
fn does_not_let_a_reason_forge_a_record_entry() {
    let repo = Repo::begin();
    decline(repo.root(), NAME, "no\n## 2026-01-01 deployed\n- sha256: abc", false).unwrap();
    assert_eq!(repo.actions(), ["started", "declined"]);
}

#[test]
fn reports_a_file_that_was_moved_or_edited_by_hand() {
    let repo = Repo::new();
    fs::write(repo.at("deployed"), "never processed").unwrap();
    assert!(repo.problems()[0].contains("record does not say"));
    fs::remove_file(repo.at("deployed")).unwrap();
    repo.submit(THING);
    start(repo.root(), NAME).unwrap();
    repo.deploy().unwrap();
    fs::write(repo.at("deployed"), "edited later").unwrap();
    assert!(repo.problems()[0].contains("edited after the decision"));
}

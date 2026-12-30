//! Code behind the command-line tools in bin/.
pub mod agent_client;
pub mod eval_checks;
pub mod pages;
pub mod release_gate;
pub mod submissions;
pub mod workflow_failures;
pub mod wrangler;

use std::path::PathBuf;

/// The repository's root folder.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("tools/ sits in the repository").to_path_buf()
}

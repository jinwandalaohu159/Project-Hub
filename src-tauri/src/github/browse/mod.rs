//! The signed-in account's repositories for the cloud view: reading them, and creating or renaming one.
//!
//! - `graphql`: GitHub's GraphQL API and the answer shapes every query shares
//! - `repos`: the account's repositories, and creating or renaming one
//! - `history`: one repository's versions (branches) and records (commits)
//! - `files`: a record's files and their contents
//! - `saved`: the repository list kept on disk, shown while the fresh one loads
//!
//! Built for a slow link to GitHub: one request brings a repository's versions together with the
//! first page of records, and files are read by their content id, which never changes, so the app
//! can keep what it has read for as long as it runs.

mod files;
mod graphql;
mod history;
mod repos;
mod saved;

pub use files::{file, path_at, tree, CloudFile, CloudPath, CloudTree};
pub use history::{records, repo_overview, CommitPage, RepoOverview};
pub use repos::{create_repo, list_repos, rename_repo, CloudRepo};
pub use saved::{
    created as saved_repo_created, forget as forget_saved_repos, load as saved_repos, renamed as saved_repo_renamed,
    save as save_repos,
};

use super::api_error;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Sends once more when the connection itself failed; GitHub's answers, errors included, are final.
fn send(call: impl Fn() -> Result<ureq::Response, ureq::Error>) -> Result<ureq::Response, String> {
    match call() {
        Err(ureq::Error::Transport(_)) => call().map_err(api_error),
        other => other.map_err(api_error),
    }
}

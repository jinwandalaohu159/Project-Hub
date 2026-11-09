//! The repository list as last loaded, kept on disk for the account it belongs to, so the cloud
//! view opens with it at once while the fresh list loads.

use super::CloudRepo;
use crate::settings;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
struct Saved {
    login: String,
    repos: Vec<CloudRepo>,
}

fn path() -> PathBuf {
    settings::app_data_dir().join("cloud-repos.json")
}

/// The list saved for `login`; None when there is none.
pub fn load(login: &str) -> Option<Vec<CloudRepo>> {
    let saved: Saved = serde_json::from_str(&fs::read_to_string(path()).ok()?).ok()?;
    (saved.login == login).then_some(saved.repos)
}

/// Best effort: without it the cloud view only opens a moment later.
pub fn save(login: &str, repos: &[CloudRepo]) {
    let saved = Saved { login: login.to_string(), repos: repos.to_vec() };
    if let Ok(json) = serde_json::to_string(&saved) {
        let _ = fs::write(path(), json);
    }
}

/// Puts a repository just created first, as the fresh list would.
pub fn created(login: &str, repo: &CloudRepo) {
    let mut repos = load(login).unwrap_or_default();
    repos.retain(|saved| saved.id != repo.id);
    repos.insert(0, repo.clone());
    save(login, &repos);
}

/// Puts the renamed repository in place of `old_full_name`, so the list opens with the new name.
pub fn renamed(login: &str, old_full_name: &str, repo: &CloudRepo) {
    if let Some(mut repos) = load(login) {
        for saved in repos.iter_mut().filter(|saved| saved.full_name.eq_ignore_ascii_case(old_full_name)) {
            *saved = repo.clone();
        }
        save(login, &repos);
    }
}

/// Forgets the saved list, e.g. when signing out.
pub fn forget() {
    let _ = fs::remove_file(path());
}

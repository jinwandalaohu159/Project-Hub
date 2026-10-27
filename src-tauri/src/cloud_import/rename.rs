//! Renaming a cloud repository everywhere Project Hub knows it: on GitHub, in the repository list
//! kept on disk, and in the address its local projects sync with.

use super::links::relink;
use crate::github::browse::{self, CloudRepo};
use crate::github::RepoRef;
use git_service::GitService;
use project_service::Project;

/// Renames `old` to `new_name` for the account `login`. Returns the repository and the ids of the
/// local projects now pointed at its new address.
pub fn rename_repo(
    token: &str,
    login: Option<&str>,
    projects: &[Project],
    old: &RepoRef,
    new_name: &str,
) -> Result<(CloudRepo, Vec<String>), String> {
    let repo = browse::rename_repo(token, &old.owner, &old.name, new_name)?;
    if let Some(login) = login {
        browse::saved_repo_renamed(login, &old.full_name(), &repo);
    }
    let new = RepoRef { owner: repo.owner.clone(), name: repo.name.clone() };
    let relinked = relink(&GitService::new(), projects, old, &new);
    Ok((repo, relinked))
}

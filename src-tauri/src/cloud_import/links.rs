//! Which cloud repositories already have a local project: the ones a project's `origin` points at.

use crate::github::{normalize_repo_url, RepoRef};
use git_service::GitService;
use project_service::Project;
use std::collections::HashMap;

/// `owner/name` of the GitHub repository a clone address points at, in lower case.
fn repo_key(url: &str) -> Option<String> {
    let url = normalize_repo_url(url).ok()?;
    Some(RepoRef::from_url(&url)?.full_name().to_lowercase())
}

/// The local project of each cloud repository that has one, by lower-case `owner/name`.
pub fn local_links(svc: &GitService, projects: &[Project]) -> HashMap<String, String> {
    projects
        .iter()
        .filter(|project| project.is_git_repo)
        .filter_map(|project| {
            let key = repo_key(&svc.get_remote_url(&project.path, "origin")?)?;
            Some((key, project.id.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clone_addresses_of_one_repository_match() {
        for url in ["https://github.com/Me/Site.git", "https://github.com/me/site", "git@github.com:me/site.git"] {
            assert_eq!(repo_key(url).as_deref(), Some("me/site"), "{url}");
        }
        assert_eq!(repo_key("https://gitlab.com/me/site.git"), None);
    }
}

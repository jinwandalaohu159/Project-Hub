//! Which cloud repositories already have a local project: the ones a project's `origin` points at.
//! A renamed repository's projects are pointed at its new address.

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

/// Points the local projects of the repository `old` at `new`'s address (after a rename), so they
/// keep syncing. Returns the ids of the projects pointed at it.
pub fn relink(svc: &GitService, projects: &[Project], old: &RepoRef, new: &RepoRef) -> Vec<String> {
    let old_key = old.full_name().to_lowercase();
    let new_url = new.clone_url();
    projects
        .iter()
        .filter(|project| project.is_git_repo && !project.missing)
        .filter(|project| {
            svc.get_remote_url(&project.path, "origin")
                .and_then(|url| repo_key(&url))
                .is_some_and(|key| key == old_key)
        })
        .filter(|project| svc.set_remote_url(&project.path, "origin", &new_url).is_ok())
        .map(|project| project.id.clone())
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

    #[test]
    fn projects_of_a_renamed_repository_follow_it() {
        let svc = GitService::new();
        let folder = |remote: &str| {
            let dir = tempfile::TempDir::new().unwrap();
            let path = dir.path().to_string_lossy().into_owned();
            svc.init_repo(&path).unwrap();
            svc.set_remote_url(&path, "origin", remote).unwrap();
            dir
        };
        let site = folder("https://github.com/Me/Site.git");
        let other = folder("https://github.com/me/other.git");
        let project = |id: &str, dir: &tempfile::TempDir| Project {
            id: id.into(),
            name: id.into(),
            path: dir.path().to_string_lossy().into_owned(),
            is_git_repo: true,
            added_at: chrono::Utc::now(),
            missing: false,
        };
        let projects = [project("site", &site), project("other", &other)];
        let repo = |name: &str| RepoRef { owner: "me".into(), name: name.into() };

        assert_eq!(relink(&svc, &projects, &repo("site"), &repo("web")), vec!["site".to_string()]);
        assert_eq!(svc.get_remote_url(&projects[0].path, "origin").unwrap(), repo("web").clone_url());
        assert_eq!(svc.get_remote_url(&projects[1].path, "origin").unwrap(), "https://github.com/me/other.git");
    }
}

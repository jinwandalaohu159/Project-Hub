//! The account's repositories: its own, those it works on, and its organizations', most recently
//! changed first; and creating or renaming one.

use super::graphql::{self, Connection, Login, Named};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Up to 1000 repositories, 100 per request.
const MAX_PAGES: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CloudRepo {
    /// GitHub's id for the repository; unlike its name it never changes.
    pub id: String,
    pub full_name: String,
    pub owner: String,
    pub name: String,
    pub description: Option<String>,
    pub private: bool,
    pub fork: bool,
    pub archived: bool,
    pub pushed_at: Option<String>,
    pub html_url: String,
    /// None while the repository has no record yet.
    pub default_branch: Option<String>,
}

const QUERY: &str = r#"
query($after: String) {
  viewer {
    repositories(first: 100, after: $after, ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER],
                 orderBy: {field: PUSHED_AT, direction: DESC}) {
      pageInfo { hasNextPage endCursor }
      nodes {
        id nameWithOwner name owner { login } description isPrivate isFork isArchived pushedAt url
        defaultBranchRef { name }
      }
    }
  }
}"#;

#[derive(Deserialize)]
struct Data {
    viewer: Viewer,
}

#[derive(Deserialize)]
struct Viewer {
    repositories: Connection<RepoNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepoNode {
    id: String,
    name_with_owner: String,
    name: String,
    owner: Login,
    description: Option<String>,
    is_private: bool,
    is_fork: bool,
    is_archived: bool,
    pushed_at: Option<String>,
    url: String,
    default_branch_ref: Option<Named>,
}

impl From<RepoNode> for CloudRepo {
    fn from(node: RepoNode) -> CloudRepo {
        CloudRepo {
            id: node.id,
            full_name: node.name_with_owner,
            owner: node.owner.login,
            name: node.name,
            description: node.description.filter(|text| !text.trim().is_empty()),
            private: node.is_private,
            fork: node.is_fork,
            archived: node.is_archived,
            pushed_at: node.pushed_at,
            html_url: node.url,
            default_branch: node.default_branch_ref.map(|branch| branch.name),
        }
    }
}

pub fn list_repos(token: &str) -> Result<Vec<CloudRepo>, String> {
    let mut repos = Vec::new();
    let mut after: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let page = graphql::query::<Data>(token, QUERY, json!({ "after": after }))?.viewer.repositories;
        repos.extend(page.nodes.into_iter().map(CloudRepo::from));
        after = page.page_info.next();
        if after.is_none() {
            break;
        }
    }
    Ok(repos)
}

/// A repository as the REST API describes it (renaming answers with one).
#[derive(Deserialize)]
struct RestRepo {
    node_id: String,
    full_name: String,
    name: String,
    owner: Login,
    description: Option<String>,
    private: bool,
    fork: bool,
    archived: bool,
    pushed_at: Option<String>,
    html_url: String,
    default_branch: Option<String>,
}

impl From<RestRepo> for CloudRepo {
    fn from(repo: RestRepo) -> CloudRepo {
        CloudRepo {
            id: repo.node_id,
            full_name: repo.full_name,
            owner: repo.owner.login,
            name: repo.name,
            description: repo.description.filter(|text| !text.trim().is_empty()),
            private: repo.private,
            fork: repo.fork,
            archived: repo.archived,
            pushed_at: repo.pushed_at,
            html_url: repo.html_url,
            default_branch: repo.default_branch,
        }
    }
}

/// `name` if GitHub takes it as is: letters, digits, `.`, `-` and `_` (GitHub would quietly turn
/// anything else into `-`, so the name would not be the one asked for).
pub fn check_repo_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("NAME_EMPTY".to_string());
    }
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    if name == "." || name == ".." || name.len() > 100 || !name.chars().all(allowed) {
        return Err("REPO_NAME_INVALID".to_string());
    }
    Ok(name)
}

/// Creates a repository for the signed-in account. `readme`: GitHub starts it with a README, so it
/// has a first record and can be browsed and imported at once.
pub fn create_repo(token: &str, name: &str, description: &str, private: bool, readme: bool) -> Result<CloudRepo, String> {
    let name = check_repo_name(name)?;
    let repo: RestRepo = super::send(|| {
        crate::github::request("POST", "/user/repos", token).send_json(json!({
            "name": name,
            "description": description.trim(),
            "private": private,
            "auto_init": readme,
        }))
    })
    .map_err(|error| match error.split_once(' ').map(|(code, _)| code) {
        Some("GITHUB_API_ERROR:422") => format!("REPO_NAME_TAKEN:{name}"),
        _ => error,
    })?
    .into_json()
    .map_err(|e| e.to_string())?;
    Ok(repo.into())
}

/// Renames `owner/name` on GitHub. Its records, versions, files and settings stay; GitHub sends
/// the old address on to the new one.
pub fn rename_repo(token: &str, owner: &str, name: &str, new_name: &str) -> Result<CloudRepo, String> {
    let new_name = check_repo_name(new_name)?;
    let repo: RestRepo = super::send(|| {
        crate::github::request("PATCH", &format!("/repos/{owner}/{name}"), token).send_json(json!({ "name": new_name }))
    })
    .map_err(|error| match error.split_once(' ').map(|(code, _)| code) {
        Some("GITHUB_API_ERROR:404") => "CLOUD_REPO_NOT_FOUND".to_string(),
        Some("GITHUB_API_ERROR:403") => "REPO_RENAME_FORBIDDEN".to_string(),
        Some("GITHUB_API_ERROR:422") => format!("REPO_NAME_TAKEN:{new_name}"),
        _ => error,
    })?
    .into_json()
    .map_err(|e| e.to_string())?;
    Ok(repo.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_names_are_the_ones_github_keeps() {
        assert_eq!(check_repo_name(" my-app.v2_x ").unwrap(), "my-app.v2_x");
        assert_eq!(check_repo_name("").unwrap_err(), "NAME_EMPTY");
        for name in ["my app", "我的", "a/b", "..", &"a".repeat(101)] {
            assert_eq!(check_repo_name(name).unwrap_err(), "REPO_NAME_INVALID", "{name}");
        }
    }

    #[test]
    fn repositories_are_read_from_graphql() {
        let answer = json!({ "data": { "viewer": { "repositories": {
            "pageInfo": { "hasNextPage": false, "endCursor": "c1" },
            "nodes": [{
                "id": "R_1", "nameWithOwner": "me/site", "name": "site", "owner": { "login": "me" }, "description": " ",
                "isPrivate": true, "isFork": false, "isArchived": false, "pushedAt": "2026-10-01T10:00:00Z",
                "url": "https://github.com/me/site", "defaultBranchRef": null
            }]
        } } } });
        let page = graphql::decode::<Data>(answer).unwrap().viewer.repositories;
        let repo = CloudRepo::from(page.nodes.into_iter().next().unwrap());
        assert_eq!((repo.full_name.as_str(), repo.private, repo.description, repo.default_branch), ("me/site", true, None, None));
    }
}

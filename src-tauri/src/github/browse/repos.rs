//! The account's repositories: its own, those it works on, and its organizations', most recently
//! changed first.

use super::graphql::{self, Connection, Login, Named};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Up to 1000 repositories, 100 per request.
const MAX_PAGES: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CloudRepo {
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
        nameWithOwner name owner { login } description isPrivate isFork isArchived pushedAt url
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repositories_are_read_from_graphql() {
        let answer = json!({ "data": { "viewer": { "repositories": {
            "pageInfo": { "hasNextPage": false, "endCursor": "c1" },
            "nodes": [{
                "nameWithOwner": "me/site", "name": "site", "owner": { "login": "me" }, "description": " ",
                "isPrivate": true, "isFork": false, "isArchived": false, "pushedAt": "2026-10-01T10:00:00Z",
                "url": "https://github.com/me/site", "defaultBranchRef": null
            }]
        } } } });
        let page = graphql::decode::<Data>(answer).unwrap().viewer.repositories;
        let repo = CloudRepo::from(page.nodes.into_iter().next().unwrap());
        assert_eq!((repo.full_name.as_str(), repo.private, repo.description, repo.default_branch), ("me/site", true, None, None));
    }
}

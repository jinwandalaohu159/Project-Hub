//! One repository's versions (branches) and records (commits), newest first.

use super::graphql::{self, Connection, Login};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone, Serialize)]
pub struct CloudBranch {
    pub name: String,
    pub last_commit_message: Option<String>,
    pub last_commit_time: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloudCommit {
    pub hash: String,
    pub message: String,
    pub body: String,
    pub author: String,
    pub time: Option<String>,
}

/// One page of a version's records, newest first.
#[derive(Debug, Clone, Serialize, Default)]
pub struct CommitPage {
    /// The version's latest record, which its files are read from.
    pub head: Option<String>,
    pub commits: Vec<CloudCommit>,
    pub total: u32,
    /// Where the next page starts; None on the last one.
    pub next: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RepoOverview {
    /// None while the repository has no record yet.
    pub default_branch: Option<String>,
    pub branches: Vec<CloudBranch>,
    pub branch_count: u32,
    /// The records of the version asked for, or of the default one.
    pub records: CommitPage,
}

const RECORDS_FRAGMENT: &str = r#"
fragment Records on Commit {
  oid
  history(first: 50, after: $after) {
    totalCount
    pageInfo { hasNextPage endCursor }
    nodes { oid messageHeadline messageBody committedDate author { name user { login } } }
  }
}"#;

const OVERVIEW_QUERY: &str = r#"
query($owner: String!, $name: String!, $branch: String!, $hasBranch: Boolean!, $after: String) {
  repository(owner: $owner, name: $name) {
    refs(refPrefix: "refs/heads/", first: 100, orderBy: {field: TAG_COMMIT_DATE, direction: DESC}) {
      totalCount
      pageInfo { hasNextPage endCursor }
      nodes { name target { ... on Commit { messageHeadline committedDate } } }
    }
    defaultBranchRef { name target @skip(if: $hasBranch) { ...Records } }
    ref(qualifiedName: $branch) @include(if: $hasBranch) { target { ...Records } }
  }
}"#;

const RECORDS_QUERY: &str = r#"
query($owner: String!, $name: String!, $branch: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    ref(qualifiedName: $branch) { target { ...Records } }
  }
}"#;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommitNode {
    oid: String,
    message_headline: String,
    message_body: String,
    committed_date: Option<String>,
    author: Option<AuthorNode>,
}

#[derive(Deserialize)]
struct AuthorNode {
    name: Option<String>,
    user: Option<Login>,
}

impl From<CommitNode> for CloudCommit {
    fn from(node: CommitNode) -> CloudCommit {
        let author = node
            .author
            .and_then(|author| author.name.filter(|name| !name.is_empty()).or(author.user.map(|user| user.login)));
        CloudCommit {
            hash: node.oid,
            message: node.message_headline,
            body: node.message_body.trim().to_string(),
            author: author.unwrap_or_default(),
            time: node.committed_date,
        }
    }
}

/// A version's latest record: with its history where records are asked for, with its title and
/// time where versions are listed.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct HeadNode {
    oid: Option<String>,
    history: Option<Connection<CommitNode>>,
    message_headline: Option<String>,
    committed_date: Option<String>,
}

#[derive(Deserialize)]
struct RefNode {
    #[serde(default)]
    name: String,
    target: Option<HeadNode>,
}

impl RefNode {
    fn into_page(self) -> CommitPage {
        let Some(head) = self.target else {
            return CommitPage::default();
        };
        let Some(history) = head.history else {
            return CommitPage { head: head.oid, ..CommitPage::default() };
        };
        CommitPage {
            head: head.oid,
            total: history.total_count,
            commits: history.nodes.into_iter().map(CloudCommit::from).collect(),
            next: history.page_info.next(),
        }
    }

    fn into_branch(self) -> CloudBranch {
        let head = self.target.unwrap_or_default();
        CloudBranch { name: self.name, last_commit_message: head.message_headline, last_commit_time: head.committed_date }
    }
}

fn qualified(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

/// A repository's versions and the first page of `branch`'s records (the default version's when
/// None), in one request.
pub fn repo_overview(token: &str, owner: &str, name: &str, branch: Option<&str>) -> Result<RepoOverview, String> {
    #[derive(Deserialize)]
    struct Data {
        repository: Option<Repository>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Repository {
        refs: Connection<RefNode>,
        default_branch_ref: Option<RefNode>,
        #[serde(rename = "ref")]
        records: Option<RefNode>,
    }

    let variables = json!({
        "owner": owner,
        "name": name,
        "branch": branch.map(qualified).unwrap_or_default(),
        "hasBranch": branch.is_some(),
        "after": null,
    });
    let repository = graphql::query::<Data>(token, &format!("{OVERVIEW_QUERY}{RECORDS_FRAGMENT}"), variables)?
        .repository
        .ok_or_else(|| "CLOUD_REPO_NOT_FOUND".to_string())?;
    let default_branch = repository.default_branch_ref.as_ref().map(|node| node.name.clone());
    let records = match branch {
        Some(_) => repository.records,
        None => repository.default_branch_ref,
    };
    Ok(RepoOverview {
        default_branch,
        branch_count: repository.refs.total_count,
        branches: repository.refs.nodes.into_iter().map(RefNode::into_branch).collect(),
        records: records.map(RefNode::into_page).unwrap_or_default(),
    })
}

/// A page of `branch`'s records, starting at `after` (None: the newest).
pub fn records(token: &str, owner: &str, name: &str, branch: &str, after: Option<&str>) -> Result<CommitPage, String> {
    #[derive(Deserialize)]
    struct Data {
        repository: Option<Repository>,
    }
    #[derive(Deserialize)]
    struct Repository {
        #[serde(rename = "ref")]
        records: Option<RefNode>,
    }

    let variables = json!({ "owner": owner, "name": name, "branch": qualified(branch), "after": after });
    let repository = graphql::query::<Data>(token, &format!("{RECORDS_QUERY}{RECORDS_FRAGMENT}"), variables)?
        .repository
        .ok_or_else(|| "CLOUD_REPO_NOT_FOUND".to_string())?;
    Ok(repository.records.map(RefNode::into_page).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_page_reads_history_and_next_page() {
        let node: RefNode = serde_json::from_value(json!({ "target": {
            "oid": "abc",
            "history": {
                "totalCount": 120,
                "pageInfo": { "hasNextPage": true, "endCursor": "abc 49" },
                "nodes": [{ "oid": "abc", "messageHeadline": "Add login", "messageBody": "Details\n",
                            "committedDate": "2026-10-02T08:00:00Z", "author": { "name": "", "user": { "login": "me" } } }]
            }
        } }))
        .unwrap();
        let page = node.into_page();
        assert_eq!((page.head.as_deref(), page.total, page.next.as_deref()), (Some("abc"), 120, Some("abc 49")));
        assert_eq!((page.commits[0].author.as_str(), page.commits[0].body.as_str()), ("me", "Details"));
    }

    #[test]
    fn versions_carry_their_latest_record() {
        let node: RefNode = serde_json::from_value(json!({
            "name": "main",
            "target": { "messageHeadline": "Fix", "committedDate": "2026-10-03T08:00:00Z" }
        }))
        .unwrap();
        let branch = node.into_branch();
        assert_eq!((branch.name.as_str(), branch.last_commit_message.as_deref()), ("main", Some("Fix")));
    }
}

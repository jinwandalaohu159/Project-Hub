//! A record's files and folders, and a file's content.

use super::graphql;
use super::{send, TIMEOUT};
use crate::github::request;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::Read;

/// Larger files are not shown; GitHub's own page is a click away.
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct CloudTreeEntry {
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    /// Content id: the same content always has the same id.
    pub sha: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloudTree {
    pub entries: Vec<CloudTreeEntry>,
    /// GitHub lists at most 100,000 entries; the rest are left out.
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CloudFile {
    pub text: Option<String>,
    pub binary: bool,
    pub too_large: bool,
}

/// One entry of a folder.
#[derive(Debug, Clone, Serialize)]
pub struct CloudFolderEntry {
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
}

/// What a path holds in a version.
#[derive(Debug, Clone)]
pub enum CloudPath {
    /// A folder: its own entries, and its id for listing everything below it with `tree`.
    Folder { id: String, entries: Vec<CloudFolderEntry> },
    File(CloudFile),
    Missing,
}

const PATH_QUERY: &str = r#"
query($owner: String!, $name: String!, $expression: String!) {
  repository(owner: $owner, name: $name) {
    object(expression: $expression) {
      __typename
      ... on Tree { oid entries { path type object { ... on Blob { byteSize } } } }
      ... on Blob { isBinary isTruncated text }
    }
  }
}"#;

/// What `path` (relative to the repository, "" for its top) holds in `branch` (None: the default
/// version), in one request.
pub fn path_at(token: &str, owner: &str, name: &str, branch: Option<&str>, path: &str) -> Result<CloudPath, String> {
    #[derive(Deserialize)]
    struct Data {
        repository: Option<Repository>,
    }
    #[derive(Deserialize)]
    struct Repository {
        object: Option<Object>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Object {
        #[serde(rename = "__typename")]
        kind: String,
        oid: Option<String>,
        #[serde(default)]
        entries: Vec<Entry>,
        #[serde(default)]
        is_binary: Option<bool>,
        #[serde(default)]
        is_truncated: bool,
        text: Option<String>,
    }
    #[derive(Deserialize)]
    struct Entry {
        path: String,
        #[serde(rename = "type")]
        kind: String,
        object: Option<Size>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Size {
        byte_size: Option<u64>,
    }

    let revision = branch.map_or_else(|| "HEAD".to_string(), |branch| format!("refs/heads/{branch}"));
    let expression = format!("{revision}:{}", path.trim_matches('/'));
    let variables = json!({ "owner": owner, "name": name, "expression": expression });
    let repository = graphql::query::<Data>(token, PATH_QUERY, variables)?
        .repository
        .ok_or_else(|| "CLOUD_REPO_NOT_FOUND".to_string())?;
    Ok(match repository.object {
        Some(object) if object.kind == "Tree" => CloudPath::Folder {
            id: object.oid.unwrap_or_default(),
            entries: object
                .entries
                .into_iter()
                .filter(|entry| entry.kind == "blob" || entry.kind == "tree")
                .map(|entry| CloudFolderEntry {
                    is_dir: entry.kind == "tree",
                    size: entry.object.and_then(|size| size.byte_size),
                    path: entry.path,
                })
                .collect(),
        },
        Some(object) if object.kind == "Blob" => CloudPath::File(CloudFile {
            binary: object.is_binary.unwrap_or(false),
            too_large: object.is_truncated,
            text: object.text.filter(|_| !object.is_truncated && object.is_binary != Some(true)),
        }),
        _ => CloudPath::Missing,
    })
}

/// Every file and folder of the record `commit`.
pub fn tree(token: &str, owner: &str, name: &str, commit: &str) -> Result<CloudTree, String> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        truncated: bool,
        tree: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        path: String,
        #[serde(rename = "type")]
        kind: String,
        size: Option<u64>,
        sha: String,
    }

    let path = format!("/repos/{owner}/{name}/git/trees/{commit}?recursive=1");
    let answer: Answer = send(|| request("GET", &path, token).timeout(TIMEOUT).call())?
        .into_json()
        .map_err(|e| e.to_string())?;
    Ok(CloudTree {
        truncated: answer.truncated,
        entries: answer
            .tree
            .into_iter()
            // Linked repositories ("commit") have no files of their own here.
            .filter(|entry| entry.kind == "blob" || entry.kind == "tree")
            .map(|entry| CloudTreeEntry { is_dir: entry.kind == "tree", path: entry.path, size: entry.size, sha: entry.sha })
            .collect(),
    })
}

/// The content with id `sha`, as text when it is text.
pub fn file(token: &str, owner: &str, name: &str, sha: &str) -> Result<CloudFile, String> {
    let path = format!("/repos/{owner}/{name}/git/blobs/{sha}");
    let response = send(|| {
        request("GET", &path, token)
            .timeout(TIMEOUT)
            .set("Accept", "application/vnd.github.raw+json")
            .call()
    })?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(decode(bytes))
}

fn decode(bytes: Vec<u8>) -> CloudFile {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return CloudFile { text: None, binary: false, too_large: true };
    }
    // As git does: a zero byte near the start means it is not text.
    if bytes.iter().take(8000).any(|byte| *byte == 0) {
        return CloudFile { text: None, binary: true, too_large: false };
    }
    match String::from_utf8(bytes) {
        Ok(text) => CloudFile { text: Some(text), binary: false, too_large: false },
        Err(_) => CloudFile { text: None, binary: true, too_large: false },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_text_binary_or_too_large() {
        assert_eq!(decode("你好".as_bytes().to_vec()).text.as_deref(), Some("你好"));
        assert!(decode(vec![0x89, b'P', b'N', b'G', 0, 1]).binary);
        assert!(decode(vec![0xff, 0xfe, b'a']).binary);
        assert!(decode(vec![b'a'; MAX_FILE_BYTES as usize + 1]).too_large);
    }
}

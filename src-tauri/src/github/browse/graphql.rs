//! GitHub's GraphQL API: sending a query, reading its answer or error, and the answer shapes
//! every query shares.

use super::{send, TIMEOUT};
use crate::github::request;
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};

pub(super) fn query<T: DeserializeOwned>(token: &str, query: &str, variables: Value) -> Result<T, String> {
    let body = json!({ "query": query, "variables": variables });
    let response: Value = send(|| request("POST", "/graphql", token).timeout(TIMEOUT).send_json(body.clone()))?
        .into_json()
        .map_err(|e| e.to_string())?;
    decode(response)
}

pub(super) fn decode<T: DeserializeOwned>(mut response: Value) -> Result<T, String> {
    if let Some(error) = response.pointer("/errors/0") {
        if error.get("type").and_then(Value::as_str) == Some("NOT_FOUND") {
            return Err("CLOUD_REPO_NOT_FOUND".to_string());
        }
        let message = error.get("message").and_then(Value::as_str).unwrap_or("unknown error");
        return Err(format!("GITHUB_API_ERROR:{message}"));
    }
    serde_json::from_value(response["data"].take()).map_err(|e| e.to_string())
}

/// A page of a list.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Connection<T> {
    #[serde(default)]
    pub total_count: u32,
    pub page_info: PageInfo,
    pub nodes: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

impl PageInfo {
    /// Where the next page starts; None on the last one.
    pub fn next(self) -> Option<String> {
        self.end_cursor.filter(|_| self.has_next_page)
    }
}

#[derive(Deserialize)]
pub(super) struct Login {
    pub login: String,
}

#[derive(Deserialize)]
pub(super) struct Named {
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_repositories_and_errors_are_reported() {
        let missing = json!({ "data": { "repository": null }, "errors": [{ "type": "NOT_FOUND", "message": "x" }] });
        assert_eq!(decode::<Value>(missing).unwrap_err(), "CLOUD_REPO_NOT_FOUND");
        let other = json!({ "errors": [{ "message": "rate limited" }] });
        assert_eq!(decode::<Value>(other).unwrap_err(), "GITHUB_API_ERROR:rate limited");
    }

    #[test]
    fn the_next_page_is_only_given_while_there_is_one() {
        let last: PageInfo = serde_json::from_value(json!({ "hasNextPage": false, "endCursor": "c1" })).unwrap();
        assert_eq!(last.next(), None);
        let more: PageInfo = serde_json::from_value(json!({ "hasNextPage": true, "endCursor": "c2" })).unwrap();
        assert_eq!(more.next().as_deref(), Some("c2"));
    }
}

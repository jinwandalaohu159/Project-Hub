//! The tools agents can call, one file per area:
//!
//! - `projects`: the projects Project Hub manages, and adding one
//! - `records`: unsaved changes, saving them as a record, the records, going back to one
//! - `versions`: a project's versions (branches): listing, creating, switching
//! - `ignore`: the rules that keep files out of records
//! - `sync`: uploading a project to its GitHub repository and downloading from it
//! - `repos`: the signed-in GitHub account's repositories: browsing them and importing one
//! - `release`: publishing versions on GitHub Releases
//!
//! Every tool's description says what it does in one sentence, then its limits and what to call
//! next. A local project is named by `project` (any path inside it, its name or id), a GitHub
//! repository by `repo`. Each tool says whether it only reads (`annotations.readOnlyHint`); the
//! settings page lists the same definitions and may try out the read-only ones.

mod ignore;
mod projects;
mod records;
mod release;
mod repos;
mod sync;
mod versions;

use super::McpHost;
use project_service::{same_path, Project};
use serde_json::{json, Value};

type Call = fn(&dyn McpHost, &str, &Value) -> Option<Result<String, String>>;

/// The areas in the order agents see their tools.
const AREAS: [(fn(&Value) -> Vec<Value>, Call); 7] = [
    (projects::definitions, projects::call),
    (records::definitions, records::call),
    (versions::definitions, versions::call),
    (ignore::definitions, ignore::call),
    (sync::definitions, sync::call),
    (repos::definitions, repos::call),
    (release::definitions, release::call),
];

pub(super) fn tools() -> Value {
    let project = json!({
        "type": "string",
        "description": "The local project: its folder (any path inside it works, e.g. your working directory), name or id."
    });
    Value::Array(AREAS.iter().flat_map(|(definitions, _)| definitions(&project)).collect())
}

pub(super) fn call_tool(host: &dyn McpHost, name: &str, args: &Value) -> Result<String, String> {
    AREAS
        .iter()
        .find_map(|(_, call)| call(host, name, args))
        .unwrap_or_else(|| Err(format!("UNKNOWN_TOOL:{name}")))
        .map_err(agent_error)
}

/// What an error means for an agent, and what to do about it; codes the app's own screens translate
/// are spelled out here.
fn agent_error(error: String) -> String {
    let (code, detail) = error.split_once(':').unwrap_or((error.as_str(), ""));
    let detail = detail.trim();
    match code {
        "GITHUB_NOT_SIGNED_IN" => "Project Hub is not signed in to GitHub. Ask the user to sign in under Settings → GitHub account, then try again.".to_string(),
        "GITHUB_UNAUTHORIZED" => "GitHub rejected Project Hub's sign-in. Ask the user to sign in again under Settings → GitHub account.".to_string(),
        "GITHUB_API_ERROR" => format!("GitHub returned an error: {detail}"),
        "CLOUD_REPO_NOT_FOUND" => "No such repository, or the signed-in account cannot see it. list_repos shows the ones it can.".to_string(),
        "REMOTE_NOT_LINKED" => "This project has no GitHub repository yet; upload_project with new_repo creates one.".to_string(),
        "SYNC_LOCAL_CHANGES" => format!("The cloud changed files that have unsaved changes here ({detail}). Save them with save_record (or have the user discard them), then download again."),
        "SYNC_NOT_IN_CLOUD" => "The cloud does not have this version yet; upload_project first.".to_string(),
        "TAG_EXISTS" => format!("The tag {detail} already marks a different record; pick a new version number."),
        "IMPORT_TARGET_EXISTS" => format!("{detail} already exists and is not empty. Ask the user for another folder name or location."),
        "PROJECT_EXISTS" => format!("{detail} is already a Project Hub project."),
        "PATH_NOT_FOUND" => format!("Not found: {detail}"),
        "NOT_A_FOLDER" => format!("Not a folder: {detail}"),
        "NAME_EMPTY" => "The name is empty.".to_string(),
        "FOLDER_EXISTS" => format!("{detail} already exists; ask the user for another name."),
        "NAME_TAKEN" => format!("There already is a file or folder named {detail} there; ask the user for another name."),
        "FOLDER_BUSY" => "Windows will not rename the folder while a program has it open (a terminal inside it, an open file). Ask the user to close those, then try again.".to_string(),
        "REPO_NAME_INVALID" => "A repository name may only have letters, digits, '.', '-' and '_'.".to_string(),
        "REPO_NAME_TAKEN" => format!("The account already has a repository named {detail}; ask the user for another name."),
        "REPO_RENAME_FORBIDDEN" => "The signed-in account may not rename this repository; only its owner or an admin can.".to_string(),
        "NAME_INVALID_CHARS" => "The name must be a single folder name without / \\ : * ? \" < > |.".to_string(),
        "VERSION_EXISTS" => format!("The project already has a version named {detail}."),
        "VERSION_DETACHED" => "The project is not on a version right now (the user may be looking at an old state); ask the user to switch to a version in Project Hub.".to_string(),
        "SAVE_PARTIAL_DURING_MERGE" => "A merge of versions is not finished yet: call save_record without paths and exclude to save all changes and finish it.".to_string(),
        "SAVE_SCOPE_CONFLICT" => "Give either paths (save only these) or exclude (save all but these), not both.".to_string(),
        "UNSAVED_BEFORE_BLANK_VERSION" => "The project has unsaved changes. Save them with save_record first, or create the version without switch.".to_string(),
        _ => error,
    }
}

fn read_only(title: &str) -> Value {
    json!({ "title": title, "readOnlyHint": true, "openWorldHint": false })
}

/// Reads from GitHub.
fn read_only_online(title: &str) -> Value {
    json!({ "title": title, "readOnlyHint": true, "openWorldHint": true })
}

/// Changes something. `destructive`: may remove what cannot be got back; `online`: talks to GitHub.
fn writes(title: &str, destructive: bool, idempotent: bool, online: bool) -> Value {
    json!({
        "title": title,
        "readOnlyHint": false,
        "destructiveHint": destructive,
        "idempotentHint": idempotent,
        "openWorldHint": online,
    })
}

fn is_read_only(name: &str) -> bool {
    tools()
        .as_array()
        .into_iter()
        .flatten()
        .find(|tool| tool["name"] == name)
        .is_some_and(|tool| tool["annotations"]["readOnlyHint"] == true)
}

/// Runs a tool for the settings page's "try it". Only read-only tools: trying must never change
/// a project.
pub(super) fn preview_tool(host: &dyn McpHost, name: &str, args: &Value) -> Result<String, String> {
    if !is_read_only(name) {
        return Err(format!("MCP_TOOL_NOT_PREVIEWABLE:{name}"));
    }
    call_tool(host, name, args)
}

fn is_inside(path: &str, root: &str) -> bool {
    let normalize = |value: &str| {
        let value = value.replace('\\', "/").trim_end_matches('/').to_string();
        if cfg!(windows) {
            value.to_lowercase()
        } else {
            value
        }
    };
    let path = normalize(path);
    let root = normalize(root);
    path == root || path.starts_with(&format!("{root}/"))
}

fn resolve_project(host: &dyn McpHost, query: &str) -> Result<Project, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("Missing \"project\".".to_string());
    }
    let projects: Vec<Project> = host.projects().into_iter().filter(|p| !p.missing).collect();
    if let Some(project) = projects.iter().find(|p| p.id == query) {
        return Ok(project.clone());
    }
    if let Some(project) = projects.iter().find(|p| same_path(&p.path, query)) {
        return Ok(project.clone());
    }
    // Deepest project containing the path wins (handles nested projects).
    if let Some(project) = projects
        .iter()
        .filter(|p| is_inside(query, &p.path))
        .max_by_key(|p| p.path.len())
    {
        return Ok(project.clone());
    }
    let by_name: Vec<&Project> = projects
        .iter()
        .filter(|p| p.name.eq_ignore_ascii_case(query))
        .collect();
    if by_name.len() == 1 {
        return Ok(by_name[0].clone());
    }
    let names: Vec<String> = projects.iter().map(|p| format!("{} ({})", p.name, p.path)).collect();
    Err(format!(
        "No Project Hub project matches \"{}\". Add the folder with add_project first. Known projects: {}",
        query,
        if names.is_empty() { "none".to_string() } else { names.join("; ") }
    ))
}

fn str_arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default().trim()
}

fn str_list(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

fn bool_arg(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// A count argument, kept within `min..=max`.
fn count_arg(args: &Value, key: &str, default: usize, min: usize, max: usize) -> usize {
    args.get(key)
        .and_then(Value::as_u64)
        .map_or(default, |n| (n as usize).clamp(min, max))
}

fn pretty(value: Value) -> Result<String, String> {
    serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
}

/// A record's id shortened the way the app shows it.
fn short_id(hash: &str) -> &str {
    &hash[..hash.len().min(7)]
}

#[cfg(test)]
mod tests {
    use crate::mcp::test_support::{call, host_with_repo, text};
    use serde_json::json;

    #[test]
    fn only_read_only_tools_can_be_tried() {
        let (host, _dir) = host_with_repo();
        let listed = super::preview_tool(&host, "list_projects", &json!({})).unwrap();
        assert!(listed.contains("Demo"));
        let refused = super::preview_tool(&host, "save_record", &json!({ "project": "Demo", "title": "x" }));
        assert!(refused.unwrap_err().starts_with("MCP_TOOL_NOT_PREVIEWABLE"));
        assert!(host.saved.lock().unwrap().is_empty());
    }

    #[test]
    fn every_tool_is_described_the_same_way() {
        let tools = super::tools();
        let tools = tools.as_array().unwrap();
        let mut names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
        for tool in tools {
            let name = tool["name"].as_str().unwrap();
            assert!(name.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{name}");
            assert!(tool["annotations"]["readOnlyHint"].is_boolean(), "{name}");
            assert!(tool["annotations"]["title"].is_string(), "{name}");
            assert!(tool["description"].as_str().unwrap().ends_with('.'), "{name}");
            for (param, schema) in tool["inputSchema"]["properties"].as_object().unwrap() {
                assert!(schema["description"].is_string(), "{name}.{param}");
            }
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), tools.len(), "tool names repeat");
        assert!(!super::is_read_only("save_record"));
        assert!(super::is_read_only("get_diff"));
    }

    #[test]
    fn unknown_project_is_tool_error() {
        let (host, _dir) = host_with_repo();
        let response = call(&host, "get_status", json!({ "project": "C:/nowhere" }));
        assert_eq!(response["result"]["isError"], true);
        assert!(text(&response).contains("add_project"));
    }
}

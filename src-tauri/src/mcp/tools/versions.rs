//! A project's versions (branches): listing them, creating one and switching between them. Unsaved
//! changes are never dropped silently: switching with some needs the agent to say what to do with
//! them, after asking the user.

use super::{bool_arg, pretty, read_only, resolve_project, str_arg, writes};
use crate::mcp::McpHost;
use git_service::GitService;
use serde_json::{json, Value};

pub(super) fn definitions(project: &Value) -> Vec<Value> {
    vec![
        json!({
            "name": "list_versions",
            "description": "List a project's versions with each one's latest record, and say which is current and whether it has unsaved changes.",
            "inputSchema": { "type": "object", "properties": { "project": project }, "required": ["project"] },
            "annotations": read_only("List versions")
        }),
        json!({
            "name": "create_version",
            "description": "Create a version: it starts from the current version's saved files, with its own records from then on.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "name": { "type": "string", "description": "Name of the new version, e.g. \"try-new-layout\"." },
                    "switch": { "type": "boolean", "description": "Switch to it right away (default false); needs no unsaved changes." }
                },
                "required": ["project", "name"]
            },
            "annotations": writes("Create version", false, false, false)
        }),
        json!({
            "name": "switch_version",
            "description": "Switch the project to another version; its files on disk change to that version's. With unsaved changes, ask the user what to do with them and pass unsaved.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "version": { "type": "string", "description": "Name of the version to switch to." },
                    "unsaved": {
                        "type": "string",
                        "enum": ["save", "draft", "discard"],
                        "description": "Only with unsaved changes. \"save\": save them as a record of the current version first. \"draft\": put them aside as the current version's draft (back when switching back). \"discard\": throw them away."
                    }
                },
                "required": ["project", "version"]
            },
            // "discard" drops unsaved changes, and only when the user said so.
            "annotations": writes("Switch version", true, true, false)
        }),
    ]
}

pub(super) fn call(host: &dyn McpHost, name: &str, args: &Value) -> Option<Result<String, String>> {
    let git = GitService::with_identity(host.identity());
    Some(match name {
        "list_versions" => list_versions(host, &git, args),
        "create_version" => create_version(host, &git, args),
        "switch_version" => switch_version(host, &git, args),
        _ => return None,
    })
}

fn list_versions(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let versions = git.get_branches(&project.path)?;
    let unsaved = git.get_status_summary(&project.path, 1).map(|summary| summary.total).unwrap_or(0);
    pretty(json!({
        "project": project.name,
        "unsaved_changes": unsaved,
        "versions": versions.iter().map(|version| json!({
            "name": version.name,
            "current": version.is_current,
            "latest_record": version.last_commit_message,
            "time": version.last_commit_time,
        })).collect::<Vec<_>>(),
    }))
}

fn create_version(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let name = str_arg(args, "name");
    if name.is_empty() {
        return Err("NAME_EMPTY".to_string());
    }
    let switch = bool_arg(args, "switch", false);
    if switch {
        git.create_and_switch_branch(&project.path, name)?;
    } else {
        git.create_branch(&project.path, name)?;
    }
    host.on_changed(&project, "version.create", name);
    Ok(if switch {
        format!("Created version {name} and switched to it.")
    } else {
        format!("Created version {name}; switch_version switches to it.")
    })
}

fn switch_version(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let path = project.path.as_str();
    let target = str_arg(args, "version");
    if target.is_empty() {
        return Err("Missing \"version\".".to_string());
    }
    let current = git.get_current_branch(path)?;
    if current == target {
        return Ok(format!("Already on version {target}."));
    }
    if !git.get_branches(path)?.iter().any(|version| version.name == target) {
        return Err(format!("The project has no version named {target}; list_versions shows them."));
    }

    let mut done = String::new();
    if git.has_unsaved_changes(path)? {
        match str_arg(args, "unsaved") {
            "save" => {
                git.save_version(path, &format!("Saved before switching to {target}"))?;
                done = format!(" The unsaved changes were saved as a record of {current}.");
            }
            "draft" => {
                git.stash_to_draft(path)?;
                done = format!(" The unsaved changes were put aside as {current}'s draft.");
            }
            "discard" => {
                git.discard_changes(path)?;
                done = " The unsaved changes were discarded.".to_string();
            }
            _ => {
                return Err(format!(
                    "Version {current} has unsaved changes. Ask the user whether to save them (unsaved: \"save\"), put them aside as a draft (\"draft\") or throw them away (\"discard\"), then call again."
                ))
            }
        }
    }
    git.switch_branch(path, target)?;
    host.on_changed(&project, "version.switch", target);
    let draft = git
        .get_draft(path)?
        .map(|_| " This version has a draft from earlier; the user can bring it back in Project Hub.")
        .unwrap_or_default();
    Ok(format!("Switched to version {target}.{done}{draft}"))
}

#[cfg(test)]
mod tests {
    use crate::mcp::test_support::{call, host_with_repo, text};
    use serde_json::json;

    #[test]
    fn versions_are_created_and_switched_without_losing_changes() {
        let (host, dir) = host_with_repo();
        let created = call(&host, "create_version", json!({ "project": "Demo", "name": "experiment" }));
        assert!(text(&created).starts_with("Created version experiment"), "{created}");

        std::fs::write(dir.path().join("a.txt"), "edited").unwrap();
        let refused = call(&host, "switch_version", json!({ "project": "Demo", "version": "experiment" }));
        assert_eq!(refused["result"]["isError"], true);
        assert!(text(&refused).contains("Ask the user"));

        let switched = call(&host, "switch_version", json!({ "project": "Demo", "version": "experiment", "unsaved": "draft" }));
        assert_eq!(switched["result"]["isError"], false, "{switched}");
        assert!(text(&switched).contains("put aside"));

        let listed = call(&host, "list_versions", json!({ "project": "Demo" }));
        let versions: serde_json::Value = serde_json::from_str(&text(&listed)).unwrap();
        let current: Vec<&str> = versions["versions"].as_array().unwrap().iter()
            .filter(|version| version["current"] == true)
            .map(|version| version["name"].as_str().unwrap())
            .collect();
        assert_eq!(current, ["experiment"]);

        let missing = call(&host, "switch_version", json!({ "project": "Demo", "version": "nope" }));
        assert!(text(&missing).contains("list_versions"));
    }
}

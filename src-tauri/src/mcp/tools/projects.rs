//! The projects Project Hub manages, and adding a folder as one.

use super::{pretty, read_only, str_arg, writes};
use crate::mcp::McpHost;
use git_service::GitService;
use project_service::same_path;
use serde_json::{json, Value};
use std::path::Path;

pub(super) fn definitions(_project: &Value) -> Vec<Value> {
    vec![
        json!({
            "name": "list_projects",
            "description": "List the local projects Project Hub manages, with their folders.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": read_only("List projects")
        }),
        json!({
            "name": "add_project",
            "description": "Add a folder on this computer as a Project Hub project. Version management is switched on for it (a first record is saved when it has none); adding a folder that already is a project just returns it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path of the folder." }
                },
                "required": ["path"]
            },
            "annotations": writes("Add project", false, true, false)
        }),
    ]
}

pub(super) fn call(host: &dyn McpHost, name: &str, args: &Value) -> Option<Result<String, String>> {
    Some(match name {
        "list_projects" => list_projects(host),
        "add_project" => add_project(host, args),
        _ => return None,
    })
}

fn list_projects(host: &dyn McpHost) -> Result<String, String> {
    let projects: Vec<Value> = host
        .projects()
        .into_iter()
        .map(|p| json!({ "name": p.name, "path": p.path, "id": p.id, "missing": p.missing }))
        .collect();
    pretty(json!(projects))
}

fn add_project(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let path = str_arg(args, "path");
    if path.is_empty() {
        return Err("Missing \"path\".".to_string());
    }
    if let Some(project) = host.projects().into_iter().find(|p| same_path(&p.path, path)) {
        return pretty(json!({ "added": false, "project": project.name, "path": project.path, "note": "Already a project." }));
    }
    if !Path::new(path).is_dir() {
        return Err(format!("NOT_A_FOLDER:{path}"));
    }
    let versioning = GitService::with_identity(host.identity()).ensure_versioned(path)?;
    let project = host.add_project(path)?;
    host.on_changed(&project, "project.add", path);
    pretty(json!({
        "added": true,
        "project": project.name,
        "path": project.path,
        "versioning_switched_on": versioning.initialized,
        "first_record_saved": versioning.initial_version,
    }))
}

#[cfg(test)]
mod tests {
    use crate::mcp::test_support::{call, host_with_repo, text};
    use serde_json::json;

    #[test]
    fn a_folder_becomes_a_project_once() {
        let (host, _dir) = host_with_repo();
        let folder = tempfile::TempDir::new().unwrap();
        std::fs::write(folder.path().join("notes.md"), "hello").unwrap();
        let path = folder.path().to_string_lossy().to_string();

        let added = call(&host, "add_project", json!({ "path": path }));
        assert_eq!(added["result"]["isError"], false, "{added}");
        assert!(text(&added).contains("\"first_record_saved\": true"), "{}", text(&added));
        assert!(folder.path().join(".git").is_dir());

        let again = call(&host, "add_project", json!({ "path": path }));
        assert!(text(&again).contains("Already a project"));
        let listed = call(&host, "list_projects", json!({}));
        assert_eq!(text(&listed).matches("\"path\"").count(), 2);
    }
}

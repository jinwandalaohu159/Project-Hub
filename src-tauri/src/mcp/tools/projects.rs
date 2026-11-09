//! The projects Project Hub manages: adding a folder as one, starting a new one, and renaming one's folder.

use super::{bool_arg, pretty, read_only, resolve_project, str_arg, writes};
use crate::mcp::McpHost;
use git_service::GitService;
use project_service::same_path;
use serde_json::{json, Value};
use std::path::Path;

pub(super) fn definitions(project: &Value) -> Vec<Value> {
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
        json!({
            "name": "create_project",
            "description": "Start a new project: make a folder and add it as a project with version management switched on, starting with a README unless told not to. Never uses a folder that already exists.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Name of the new folder, without a path." },
                    "location": { "type": "string", "description": "Folder to make it in (default: the import folder from Project Hub's settings, see list_repos)." },
                    "description": { "type": "string", "description": "One line about the project, written into its README." },
                    "readme": { "type": "boolean", "description": "Start it with a README saved as a record (default true)." }
                },
                "required": ["name"]
            },
            "annotations": writes("Create project", false, false, false)
        }),
        json!({
            "name": "rename_project",
            "description": "Rename a project's folder on disk. Its records, versions and GitHub link stay; use the new path afterwards. Ask the user first: terminals and editors open in the old folder need to reopen it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "name": { "type": "string", "description": "New folder name, without a path." }
                },
                "required": ["project", "name"]
            },
            "annotations": writes("Rename project", false, true, false)
        }),
    ]
}

pub(super) fn call(host: &dyn McpHost, name: &str, args: &Value) -> Option<Result<String, String>> {
    Some(match name {
        "list_projects" => list_projects(host),
        "add_project" => add_project(host, args),
        "create_project" => create_project(host, args),
        "rename_project" => rename_project(host, args),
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

fn create_project(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let location = match str_arg(args, "location") {
        "" => crate::cloud_import::import_dir(&host.settings()).path,
        location => location.to_string(),
    };
    let readme = bool_arg(args, "readme", true).then_some(str_arg(args, "description"));
    let git = GitService::with_identity(host.identity());
    let folder = crate::new_project::start(&git, Path::new(&location), str_arg(args, "name"), readme)?;
    let path = folder.to_string_lossy().into_owned();
    let project = host.add_project(&path).inspect_err(|_| crate::new_project::discard(&folder))?;
    host.on_changed(&project, "project.create", &path);
    pretty(json!({ "project": project.name, "path": project.path, "next": "Use this path as project with the other tools." }))
}

fn rename_project(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let renamed = host.rename_project(&project.id, str_arg(args, "name"))?;
    host.on_changed(&renamed, "project.rename", &format!("{} -> {}", project.name, renamed.name));
    pretty(json!({ "project": renamed.name, "path": renamed.path, "old_path": project.path }))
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

    #[test]
    fn a_new_project_gets_a_folder_of_its_own() {
        let (host, _dir) = host_with_repo();
        let root = tempfile::TempDir::new().unwrap();
        let location = root.path().to_string_lossy().to_string();
        let created = call(&host, "create_project", json!({ "name": "fresh", "location": location }));
        assert_eq!(created["result"]["isError"], false, "{created}");
        assert!(root.path().join("fresh").join(".git").is_dir());
        let again = call(&host, "create_project", json!({ "name": "fresh", "location": location }));
        assert_eq!(again["result"]["isError"], true);
        assert!(text(&again).contains("already exists"));
    }

    #[test]
    fn a_project_folder_is_renamed() {
        let (host, dir) = host_with_repo();
        // Next to the temporary folder, under a name no other test uses.
        let name = format!("renamed{}", dir.path().file_name().unwrap().to_string_lossy());
        let renamed = call(&host, "rename_project", json!({ "project": "Demo", "name": name }));
        assert_eq!(renamed["result"]["isError"], false, "{renamed}");
        let new_path = dir.path().parent().unwrap().join(&name);
        assert!(new_path.join(".git").is_dir());
        assert!(!dir.path().exists());
        assert!(text(&renamed).contains(&format!("\"project\": \"{name}\"")));
        // Put back so the temporary folder is cleaned up.
        std::fs::rename(&new_path, dir.path()).unwrap();
    }
}

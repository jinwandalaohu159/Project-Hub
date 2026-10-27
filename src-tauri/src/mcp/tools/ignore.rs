//! The rules that keep files out of records: the project's .gitignore and Project Hub's defaults.

use super::{count_arg, pretty, read_only, resolve_project, str_arg, str_list, writes};
use crate::mcp::McpHost;
use git_service::GitService;
use serde_json::{json, Value};

pub(super) fn definitions(project: &Value) -> Vec<Value> {
    vec![
        json!({
            "name": "get_ignore_rules",
            "description": "Show which files are kept out of records: the project's .gitignore rules, Project Hub's default rules and the paths hidden right now.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "limit": { "type": "integer", "description": "How many hidden paths to list (default 100, max 1000)." }
                },
                "required": ["project"]
            },
            "annotations": read_only("Ignore rules")
        }),
        json!({
            "name": "update_ignore_rules",
            "description": "Add or remove .gitignore rules (gitignore syntax, e.g. \"node_modules/\", \"*.log\", \"/build/\"). Files earlier records contain that the new rules hide stop being saved but stay on disk. Then call save_record to record the change.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "add": { "type": "array", "items": { "type": "string" }, "description": "Rules to add." },
                    "remove": { "type": "array", "items": { "type": "string" }, "description": "Rules to remove, written exactly as they appear." }
                },
                "required": ["project"]
            },
            // Changes .gitignore; files stay on disk and the records keep them.
            "annotations": writes("Update ignore rules", false, true, false)
        }),
    ]
}

pub(super) fn call(host: &dyn McpHost, name: &str, args: &Value) -> Option<Result<String, String>> {
    let git = GitService::with_identity(host.identity());
    Some(match name {
        "get_ignore_rules" => get_ignore_rules(host, &git, args),
        "update_ignore_rules" => update_ignore_rules(host, &git, args),
        _ => return None,
    })
}

fn get_ignore_rules(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let rules = git.ignore_rules(&project.path, count_arg(args, "limit", 100, 1, 1000))?;
    pretty(json!({
        "project": project.name,
        "gitignore_rules": rules.rules,
        "default_rules": rules.defaults,
        "hidden_now": rules.hidden,
        "hidden_total": rules.hidden_total,
    }))
}

fn update_ignore_rules(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let (add, remove) = (str_list(args, "add"), str_list(args, "remove"));
    if add.is_empty() && remove.is_empty() {
        return Err("Give \"add\" and/or \"remove\".".to_string());
    }
    let update = git.update_ignore_rules(&project.path, &add, &remove)?;
    let changed = !update.added.is_empty() || !update.removed.is_empty();
    if changed {
        host.on_changed(&project, "ignore.update", &format!("hide {:?}, unhide {:?}", update.added, update.removed));
    }
    pretty(json!({
        "added": update.added,
        "removed": update.removed,
        "unchanged": update.unchanged,
        "stopped_saving": update.stopped_saving,
        "next": if changed { "Call save_record to record the new rules." } else { "Nothing changed." },
    }))
}

#[cfg(test)]
mod tests {
    use crate::mcp::test_support::{call, host_with_repo, text};
    use serde_json::json;

    #[test]
    fn agents_can_hide_files_and_save_the_rules() {
        let (host, dir) = host_with_repo();
        std::fs::create_dir_all(dir.path().join("dist")).unwrap();
        std::fs::write(dir.path().join("dist").join("app.js"), "built").unwrap();

        let updated = call(&host, "update_ignore_rules", json!({ "project": "Demo", "add": ["dist/"] }));
        assert!(text(&updated).contains("\"added\"") && text(&updated).contains("dist/"), "{}", text(&updated));

        let rules = call(&host, "get_ignore_rules", json!({ "project": "Demo" }));
        assert!(text(&rules).contains("\"gitignore_rules\"") && text(&rules).contains("dist/"), "{}", text(&rules));

        let saved = call(&host, "save_record", json!({ "project": "Demo", "title": "Hide build output" }));
        assert_eq!(saved["result"]["isError"], false, "{saved}");

        let refused = call(&host, "update_ignore_rules", json!({ "project": "Demo", "add": ["*"] }));
        assert_eq!(refused["result"]["isError"], true);
    }
}

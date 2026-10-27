//! A project's unsaved changes and records: what changed, saving it as a record, the records of
//! the current version, and going back to one of them.

use super::{count_arg, pretty, read_only, resolve_project, short_id, str_arg, writes};
use crate::mcp::McpHost;
use git_service::{CommitLog, GitService};
use serde_json::{json, Value};

const DEFAULT_DIFF_BYTES: usize = 60_000;

pub(super) fn definitions(project: &Value) -> Vec<Value> {
    vec![
        json!({
            "name": "get_status",
            "description": "Show a project's current version, its unsaved changes, its draft (unsaved changes put aside earlier) and its latest records.",
            "inputSchema": { "type": "object", "properties": { "project": project }, "required": ["project"] },
            "annotations": read_only("Project status")
        }),
        json!({
            "name": "get_diff",
            "description": "Return the patch of all unsaved changes, new files included, to describe them before saving.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "max_bytes": { "type": "integer", "description": "Cut the patch after this many bytes (default 60000)." }
                },
                "required": ["project"]
            },
            "annotations": read_only("Unsaved changes")
        }),
        json!({
            "name": "save_record",
            "description": "Save all unsaved changes as a new record of the current version.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "title": { "type": "string", "description": "One-line summary of the change." },
                    "description": { "type": "string", "description": "Details: what changed and why." }
                },
                "required": ["project", "title"]
            },
            // Adds a record; nothing existing is changed or lost.
            "annotations": writes("Save record", false, false, false)
        }),
        json!({
            "name": "list_records",
            "description": "List the records of the current version, newest first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "limit": { "type": "integer", "description": "How many (default 20, max 100)." }
                },
                "required": ["project"]
            },
            "annotations": read_only("List records")
        }),
        json!({
            "name": "restore_record",
            "description": "Bring the project's files back to a record of the current version. Unsaved changes are not lost: they are put aside as the version's draft. Newer records stay and can be restored the same way.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project,
                    "record": { "type": "string", "description": "The record's id from list_records (the first 7 characters are enough)." }
                },
                "required": ["project", "record"]
            },
            // Rewrites the files on disk, but keeps everything it replaces.
            "annotations": writes("Restore record", false, true, false)
        }),
    ]
}

pub(super) fn call(host: &dyn McpHost, name: &str, args: &Value) -> Option<Result<String, String>> {
    let git = GitService::with_identity(host.identity());
    Some(match name {
        "get_status" => get_status(host, &git, args),
        "get_diff" => get_diff(host, &git, args),
        "save_record" => save_record(host, &git, args),
        "list_records" => list_records(host, &git, args),
        "restore_record" => restore_record(host, &git, args),
        _ => return None,
    })
}

/// A record as every tool shows it.
pub(super) fn record_json(record: &CommitLog) -> Value {
    json!({
        "record": short_id(&record.hash),
        "title": record.message,
        "description": record.body,
        "author": record.author,
        "time": record.time,
        "current": record.is_current,
    })
}

fn get_status(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let version = git.get_current_branch(&project.path)?;
    let status = git.settled(&project.path, |git| git.get_status_summary(&project.path, 200))?;
    let draft = git.get_draft(&project.path)?;
    let records = git.get_log(&project.path, 5)?;
    pretty(json!({
        "project": project.name,
        "path": project.path,
        "version": version,
        "unsaved_changes": status.files,
        "unsaved_total": status.total,
        "draft": draft.map(|draft| json!({ "files": draft.files, "time": draft.time })),
        "latest_records": records.iter().map(record_json).collect::<Vec<_>>(),
    }))
}

fn get_diff(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let max_bytes = count_arg(args, "max_bytes", DEFAULT_DIFF_BYTES, 1_000, 2_000_000);
    let diff = git.worktree_diff(&project.path, max_bytes)?;
    Ok(if diff.trim().is_empty() { "No unsaved changes.".to_string() } else { diff })
}

fn save_record(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let title = str_arg(args, "title");
    if title.is_empty() {
        return Err("Missing \"title\".".to_string());
    }
    git.ensure_versioned(&project.path)?;
    if !git.has_unsaved_changes(&project.path)? {
        return Ok("Nothing to save: the project has no unsaved changes.".to_string());
    }
    let description = str_arg(args, "description");
    let message = if description.is_empty() { title.to_string() } else { format!("{title}\n\n{description}") };
    let before = git.get_repo_state(&project.path)?.head;
    git.save_version(&project.path, &message)?;
    // E.g. an empty folder that could not be given its marker: nothing was recorded.
    if git.get_repo_state(&project.path)?.head == before {
        return Ok("Nothing to save: the unsaved changes could not be recorded.".to_string());
    }
    host.on_changed(&project, "save.create", title);
    let version = git.get_current_branch(&project.path).unwrap_or_default();
    Ok(match git.get_log(&project.path, 1)?.first() {
        Some(record) => format!("Saved record {} \"{}\" in version {version}.", short_id(&record.hash), record.message),
        None => "Saved.".to_string(),
    })
}

fn list_records(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let records = git.get_log(&project.path, count_arg(args, "limit", 20, 1, 100))?;
    pretty(json!(records.iter().map(record_json).collect::<Vec<_>>()))
}

fn restore_record(host: &dyn McpHost, git: &GitService, args: &Value) -> Result<String, String> {
    let project = resolve_project(host, str_arg(args, "project"))?;
    let record = str_arg(args, "record");
    if record.is_empty() {
        return Err("Missing \"record\".".to_string());
    }
    let outcome = git.restore_commit(&project.path, record)?;
    let restored = git.get_log(&project.path, 100)?.into_iter().find(|entry| entry.is_current);
    let title = restored.as_ref().map(|entry| entry.message.clone()).unwrap_or_default();
    host.on_changed(&project, "save.restore", &format!("{} {title}", short_id(record)));
    let draft_note = if outcome.draft_saved { " The unsaved changes were put aside as the version's draft." } else { "" };
    Ok(format!("The files are back at record {} \"{title}\".{draft_note}", short_id(record)))
}

#[cfg(test)]
mod tests {
    use crate::mcp::test_support::{call, host_with_repo, text};
    use serde_json::json;

    #[test]
    fn save_list_and_restore_records_through_a_subfolder_path() {
        let (host, dir) = host_with_repo();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src").join("b.txt"), "two").unwrap();
        let sub = dir.path().join("src").to_string_lossy().to_string();

        let diff = call(&host, "get_diff", json!({ "project": sub }));
        assert!(text(&diff).contains("b.txt"));

        let saved = call(&host, "save_record", json!({ "project": sub, "title": "Add b", "description": "Because." }));
        assert_eq!(saved["result"]["isError"], false, "{saved}");
        assert!(text(&saved).starts_with("Saved record"));
        assert_eq!(host.saved.lock().unwrap().as_slice(), ["Add b"]);

        let records = call(&host, "list_records", json!({ "project": "Demo", "limit": 2 }));
        let listed: serde_json::Value = serde_json::from_str(&text(&records)).unwrap();
        assert_eq!(listed[0]["title"], "Add b");
        assert_eq!(listed[0]["description"], "Because.");
        assert_eq!(listed[0]["author"], "Agent");
        let first = listed[1]["record"].as_str().unwrap().to_string();

        let again = call(&host, "save_record", json!({ "project": "Demo", "title": "noop" }));
        assert!(text(&again).starts_with("Nothing to save"));

        std::fs::write(dir.path().join("a.txt"), "edited").unwrap();
        let restored = call(&host, "restore_record", json!({ "project": "Demo", "record": first }));
        assert_eq!(restored["result"]["isError"], false, "{restored}");
        assert!(text(&restored).contains("put aside as the version's draft"), "{}", text(&restored));
        assert!(!dir.path().join("src").join("b.txt").exists());
        let status = call(&host, "get_status", json!({ "project": "Demo" }));
        assert!(text(&status).contains("\"draft\": {"), "{}", text(&status));
    }
}

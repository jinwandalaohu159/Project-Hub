//! The signed-in GitHub account's repositories, as the app's cloud view shows them: listing them,
//! reading a version's records and files without downloading anything, importing one to this
//! computer as a local project, and creating or renaming one.

use super::{bool_arg, count_arg, pretty, read_only_online, short_id, str_arg, writes};
use crate::cloud_import;
use crate::github::browse::{self, CloudPath, CommitPage};
use crate::github::{self, normalize_repo_url, RepoRef};
use crate::mcp::McpHost;
use git_service::GitService;
use serde_json::{json, Value};

/// A recursive file list stops here.
const MAX_LISTED: usize = 2000;

pub(super) fn definitions(_project: &Value) -> Vec<Value> {
    let repo = json!({
        "type": "string",
        "description": "The GitHub repository: owner/name, its address, or just the name for the signed-in account's own."
    });
    let version = json!({ "type": "string", "description": "Version (branch) name (default: the repository's default version)." });
    vec![
        json!({
            "name": "list_repos",
            "description": "List the repositories of the GitHub account signed in to Project Hub, public and private, most recently changed first; each says whether it already has a local project, and the answer gives the folder import_repo puts repositories in.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Only repositories whose name or description contains this." },
                    "limit": { "type": "integer", "description": "How many (default 100, max 1000)." }
                }
            },
            "annotations": read_only_online("List repositories")
        }),
        json!({
            "name": "get_repo_history",
            "description": "Show a GitHub repository's versions and one version's records, newest first, 50 at a time.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo": repo,
                    "version": version,
                    "cursor": { "type": "string", "description": "next_cursor from the previous answer, to get the next 50 (pass the same version)." }
                },
                "required": ["repo"]
            },
            "annotations": read_only_online("Repository history")
        }),
        json!({
            "name": "list_repo_files",
            "description": "List the files and folders of a GitHub repository's version without downloading it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo": repo,
                    "version": version,
                    "path": { "type": "string", "description": "Folder inside the repository (default: the top)." },
                    "recursive": { "type": "boolean", "description": "Include everything below the folder, up to 2000 entries (default false)." }
                },
                "required": ["repo"]
            },
            "annotations": read_only_online("List repository files")
        }),
        json!({
            "name": "read_repo_file",
            "description": "Read a text file of a GitHub repository's version without downloading the repository.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo": repo,
                    "path": { "type": "string", "description": "The file's path inside the repository, e.g. \"src/main.rs\"." },
                    "version": version
                },
                "required": ["repo", "path"]
            },
            "annotations": read_only_online("Read repository file")
        }),
        json!({
            "name": "import_repo",
            "description": "Download a GitHub repository with all its records into a new folder and add it as a local project, ready for the other tools. A repository that already has a local project is not downloaded again.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo": repo,
                    "location": { "type": "string", "description": "Folder to put it in (default: the import folder from Project Hub's settings, see list_repos)." },
                    "folder": { "type": "string", "description": "Name of the new folder (default: the repository's name)." }
                },
                "required": ["repo"]
            },
            // Creates a folder and a project; never writes into an existing folder.
            "annotations": writes("Import repository", false, true, true)
        }),
        json!({
            "name": "create_repo",
            "description": "Create a GitHub repository for the account signed in to Project Hub. Ask the user whether it should be private. To put a local project in it, use upload_project with new_repo instead.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Name: letters, digits, '.', '-' and '_'." },
                    "private": { "type": "boolean", "description": "Only the account (and people it invites) can see it (default true)." },
                    "description": { "type": "string", "description": "One line about the repository." },
                    "readme": { "type": "boolean", "description": "Start it with a README, so it can be browsed and imported at once (default true)." }
                },
                "required": ["name"]
            },
            "annotations": writes("Create repository", false, false, true)
        }),
        json!({
            "name": "rename_repo",
            "description": "Rename a GitHub repository. Its records, versions, files and settings stay, GitHub forwards the old address, and its local projects are pointed at the new one. Ask the user first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo": repo,
                    "name": { "type": "string", "description": "New name: letters, digits, '.', '-' and '_'." }
                },
                "required": ["repo", "name"]
            },
            "annotations": writes("Rename repository", false, true, true)
        }),
    ]
}

pub(super) fn call(host: &dyn McpHost, name: &str, args: &Value) -> Option<Result<String, String>> {
    Some(match name {
        "list_repos" => list_repos(host, args),
        "get_repo_history" => get_repo_history(host, args),
        "list_repo_files" => list_repo_files(host, args),
        "read_repo_file" => read_repo_file(host, args),
        "import_repo" => import_repo(host, args),
        "create_repo" => create_repo(args),
        "rename_repo" => rename_repo(host, args),
        _ => return None,
    })
}

fn token() -> Result<String, String> {
    github::load_token().ok_or_else(|| "GITHUB_NOT_SIGNED_IN".to_string())
}

/// The repository `repo` names: owner/name, an address, or a name of the signed-in account's.
fn repo_arg(host: &dyn McpHost, args: &Value) -> Result<RepoRef, String> {
    let value = str_arg(args, "repo");
    if value.is_empty() {
        return Err("Missing \"repo\".".to_string());
    }
    if let Some(repo) = normalize_repo_url(value).ok().and_then(|url| RepoRef::from_url(&url)) {
        return Ok(repo);
    }
    if value.contains('/') {
        return Err(format!("\"{value}\" is not a GitHub repository; give owner/name."));
    }
    let owner = host.settings().github.map(|account| account.login).ok_or_else(|| "GITHUB_NOT_SIGNED_IN".to_string())?;
    Ok(RepoRef { owner, name: value.to_string() })
}

/// The version argument; None for the repository's default one.
fn version_arg(args: &Value) -> Option<&str> {
    Some(str_arg(args, "version")).filter(|version| !version.is_empty())
}

fn local_paths(host: &dyn McpHost) -> impl Fn(&str) -> Option<String> {
    let projects = host.projects();
    let links = cloud_import::local_links(&GitService::new(), &projects);
    move |full_name: &str| {
        let id = links.get(&full_name.to_lowercase())?;
        projects.iter().find(|project| &project.id == id).map(|project| project.path.clone())
    }
}

fn list_repos(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let settings = host.settings();
    let repos = browse::list_repos(&token()?)?;
    let local_path = local_paths(host);
    let query = str_arg(args, "query").to_lowercase();
    let matching: Vec<_> = repos
        .iter()
        .filter(|repo| {
            query.is_empty()
                || repo.full_name.to_lowercase().contains(&query)
                || repo.description.as_deref().unwrap_or_default().to_lowercase().contains(&query)
        })
        .collect();
    pretty(json!({
        "account": settings.github.as_ref().map(|account| account.login.clone()),
        "import_location": cloud_import::import_dir(&settings).path,
        "total": matching.len(),
        "repos": matching.iter().take(count_arg(args, "limit", 100, 1, 1000)).map(|repo| json!({
            "repo": repo.full_name,
            "private": repo.private,
            "description": repo.description,
            "default_version": repo.default_branch,
            "updated": repo.pushed_at,
            "fork": repo.fork,
            "archived": repo.archived,
            "local_project": local_path(&repo.full_name),
        })).collect::<Vec<_>>(),
    }))
}

fn records_json(page: &CommitPage) -> Vec<Value> {
    page.commits
        .iter()
        .map(|record| json!({
            "record": short_id(&record.hash),
            "title": record.message,
            "description": record.body,
            "author": record.author,
            "time": record.time,
        }))
        .collect()
}

fn get_repo_history(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let repo = repo_arg(host, args)?;
    let token = token()?;
    let cursor = str_arg(args, "cursor");
    if !cursor.is_empty() {
        let version = version_arg(args).ok_or_else(|| "Pass the version of the previous answer together with cursor.".to_string())?;
        let page = browse::records(&token, &repo.owner, &repo.name, version, Some(cursor))?;
        return pretty(json!({
            "repo": repo.full_name(),
            "version": version,
            "records": records_json(&page),
            "total": page.total,
            "next_cursor": page.next,
        }));
    }
    let overview = browse::repo_overview(&token, &repo.owner, &repo.name, version_arg(args))?;
    pretty(json!({
        "repo": repo.full_name(),
        "version": version_arg(args).map(str::to_string).or(overview.default_branch.clone()),
        "default_version": overview.default_branch,
        "versions": overview.branches.iter().map(|version| json!({
            "name": version.name,
            "latest_record": version.last_commit_message,
            "time": version.last_commit_time,
        })).collect::<Vec<_>>(),
        "version_count": overview.branch_count,
        "records": records_json(&overview.records),
        "total": overview.records.total,
        "next_cursor": overview.records.next,
    }))
}

fn list_repo_files(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let repo = repo_arg(host, args)?;
    let token = token()?;
    let folder = str_arg(args, "path").trim_matches('/');
    let version = version_arg(args);
    let (id, entries) = match browse::path_at(&token, &repo.owner, &repo.name, version, folder)? {
        CloudPath::Folder { id, entries } => (id, entries),
        CloudPath::File(_) => return Err(format!("{folder} is a file; read it with read_repo_file.")),
        CloudPath::Missing => return Err(format!("Nothing at \"{folder}\" in this version; list_repo_files without path shows the top.")),
    };
    let kind = |is_dir: bool| if is_dir { "folder" } else { "file" };
    let (listed, truncated): (Vec<Value>, bool) = if bool_arg(args, "recursive", false) {
        let below = browse::tree(&token, &repo.owner, &repo.name, &id)?;
        let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let all = below.entries.len();
        let listed = below
            .entries
            .into_iter()
            .take(MAX_LISTED)
            .map(|entry| json!({ "path": format!("{prefix}{}", entry.path), "type": kind(entry.is_dir), "size": entry.size }))
            .collect();
        (listed, below.truncated || all > MAX_LISTED)
    } else {
        let listed = entries
            .into_iter()
            .map(|entry| json!({ "path": entry.path, "type": kind(entry.is_dir), "size": entry.size }))
            .collect();
        (listed, false)
    };
    pretty(json!({
        "repo": repo.full_name(),
        "version": version,
        "path": folder,
        "entries": listed,
        "truncated": truncated,
    }))
}

fn read_repo_file(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let repo = repo_arg(host, args)?;
    let path = str_arg(args, "path").trim_matches('/');
    if path.is_empty() {
        return Err("Missing \"path\".".to_string());
    }
    match browse::path_at(&token()?, &repo.owner, &repo.name, version_arg(args), path)? {
        CloudPath::File(file) => match file.text {
            Some(text) => Ok(text),
            None if file.binary => Ok(format!("{path} is a binary file; its content is not shown.")),
            None => Ok(format!("{path} is too large to show here; import_repo downloads the repository.")),
        },
        CloudPath::Folder { .. } => Err(format!("{path} is a folder; list it with list_repo_files.")),
        CloudPath::Missing => Err(format!("No file \"{path}\" in this version; list_repo_files shows what there is.")),
    }
}

fn import_repo(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let repo = repo_arg(host, args)?;
    if let Some(path) = local_paths(host)(&repo.full_name()) {
        return pretty(json!({
            "imported": false,
            "path": path,
            "note": "The repository already has this local project; use it with the other tools (download_project brings it up to date).",
        }));
    }
    let token = token()?;
    let location = match str_arg(args, "location") {
        "" => cloud_import::import_dir(&host.settings()).path,
        location => location.to_string(),
    };
    let folder = match str_arg(args, "folder") {
        "" => repo.name.clone(),
        folder => folder.to_string(),
    };
    let target = cloud_import::target_folder(&location, &folder)?;
    let git = GitService::with_identity(host.identity());
    git.clone_into(&repo.clone_url(), &target, Some(&token))?;
    let path = target.to_string_lossy().into_owned();
    git.ensure_versioned(&path)?;
    let project = host.add_project(&path)?;
    host.on_changed(&project, "cloud.import", &repo.full_name());
    pretty(json!({
        "imported": true,
        "project": project.name,
        "path": project.path,
        "next": "Use the other tools with this path as project.",
    }))
}

fn create_repo(args: &Value) -> Result<String, String> {
    let repo = browse::create_repo(
        &token()?,
        str_arg(args, "name"),
        str_arg(args, "description"),
        bool_arg(args, "private", true),
        bool_arg(args, "readme", true),
    )?;
    pretty(json!({ "repo": repo.full_name, "private": repo.private, "address": repo.html_url }))
}

fn rename_repo(host: &dyn McpHost, args: &Value) -> Result<String, String> {
    let repo = repo_arg(host, args)?;
    let login = host.settings().github.map(|account| account.login);
    let projects = host.projects();
    let (renamed, relinked) = cloud_import::rename_repo(&token()?, login.as_deref(), &projects, &repo, str_arg(args, "name"))?;
    let relinked: Vec<&str> = projects
        .iter()
        .filter(|project| relinked.contains(&project.id))
        .map(|project| project.path.as_str())
        .collect();
    pretty(json!({
        "repo": renamed.full_name,
        "address": renamed.html_url,
        "local_projects_relinked": relinked,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::test_support::host_with_repo;

    #[test]
    fn repositories_are_named_in_several_ways() {
        let (host, _dir) = host_with_repo();
        for value in ["me/site", "https://github.com/me/site", "git@github.com:me/site.git"] {
            let repo = repo_arg(&host, &json!({ "repo": value })).unwrap();
            assert_eq!(repo.full_name(), "me/site", "{value}");
        }
        // A bare name needs the signed-in account, which the test host has none of.
        assert_eq!(repo_arg(&host, &json!({ "repo": "site" })).unwrap_err(), "GITHUB_NOT_SIGNED_IN");
        assert!(repo_arg(&host, &json!({ "repo": "a/b/c" })).is_err());
    }
}

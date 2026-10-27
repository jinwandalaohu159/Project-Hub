//! Local MCP server so coding agents can inspect changes and save versions through Project Hub.
//! Two transports share the same handlers: streamable HTTP inside the running app, and stdio
//! (`project-hub.exe --mcp`) for agents that only launch commands.
//!
//! `protocol` answers JSON-RPC messages (and runs the stdio loop), `tools` implements the tools
//! agents call, `http` serves them to local clients.

mod http;
mod protocol;
mod tools;
#[cfg(test)]
mod test_support;

use crate::settings::AppSettings;
use git_service::Identity;
use project_service::Project;

pub use http::{endpoint, McpServer};
pub use protocol::run_stdio;

/// The tool definitions agents get from `tools/list`, for the settings page to show.
pub fn tool_catalog() -> serde_json::Value {
    tools::tools()
}

/// Runs a read-only tool on behalf of the settings page; refuses tools that would change anything.
pub fn try_read_only_tool(host: &dyn McpHost, name: &str, args: &serde_json::Value) -> Result<String, String> {
    tools::preview_tool(host, name, args)
}

pub trait McpHost: Send + Sync {
    fn projects(&self) -> Vec<Project>;
    fn identity(&self) -> Option<Identity>;
    /// The app's settings (GitHub account, import folder…).
    fn settings(&self) -> AppSettings;
    /// Adds the folder at `path` (already version-managed) to the project list.
    fn add_project(&self, path: &str) -> Result<Project, String>;
    /// Renames the project's folder (ProjectService::rename_project).
    fn rename_project(&self, id: &str, name: &str) -> Result<Project, String>;
    /// A tool changed `project`: its records (`save.*`), versions (`version.*`), hidden files
    /// (`ignore.update`), cloud copy (`cloud.*`) or releases (`release.*`). `summary` says what,
    /// for the project's log.
    fn on_changed(&self, project: &Project, action: &str, summary: &str);
}

/// `project-hub.exe --mcp` host: reads the same project list and settings the app uses.
pub struct FileHost;

impl McpHost for FileHost {
    fn projects(&self) -> Vec<Project> {
        let storage = crate::settings::projects_storage_path();
        project_service::ProjectService::new(&storage.to_string_lossy()).list_projects()
    }

    fn identity(&self) -> Option<Identity> {
        crate::settings::load_settings().effective_identity()
    }

    fn settings(&self) -> AppSettings {
        crate::settings::load_settings()
    }

    fn add_project(&self, path: &str) -> Result<Project, String> {
        let storage = crate::settings::projects_storage_path();
        project_service::ProjectService::new(&storage.to_string_lossy()).add_project(path)
    }

    fn rename_project(&self, id: &str, name: &str) -> Result<Project, String> {
        let storage = crate::settings::projects_storage_path();
        project_service::ProjectService::new(&storage.to_string_lossy()).rename_project(id, name)
    }

    fn on_changed(&self, project: &Project, action: &str, summary: &str) {
        crate::logs::append_project_log(&project.id, &project.name, action, &format!("{}: {} (MCP)", project.name, summary));
    }
}

pub fn exe_path() -> String {
    std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_default()
}

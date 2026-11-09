//! Running the in-app MCP server and reporting its status.

use super::git::identity_of;
use super::preferences::update_settings;
use crate::logs::append_project_log;
use crate::{mcp, settings, AppState};
use serde::Serialize;
use std::sync::Arc;
use tauri::{Emitter, Manager};

pub(crate) const REPO_CHANGED_EVENT: &str = "repo-changed";
/// An agent added a project: the window reloads the project list.
pub(crate) const PROJECTS_CHANGED_EVENT: &str = "projects-changed";

#[derive(Default)]
pub struct McpRuntime {
    server: Option<mcp::McpServer>,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct McpStatus {
    enabled: bool,
    port: u16,
    running: bool,
    error: Option<String>,
    url: String,
    exe_path: String,
}

pub(crate) struct AppHost {
    app: tauri::AppHandle,
}

impl mcp::McpHost for AppHost {
    fn projects(&self) -> Vec<project_service::Project> {
        self.app
            .state::<AppState>()
            .project_service
            .lock()
            .map(|service| service.list_projects())
            .unwrap_or_default()
    }

    fn identity(&self) -> Option<git_service::Identity> {
        identity_of(&self.app.state::<AppState>())
    }

    fn settings(&self) -> settings::AppSettings {
        self.app.state::<AppState>().settings.lock().map(|settings| settings.clone()).unwrap_or_default()
    }

    fn add_project(&self, path: &str) -> Result<project_service::Project, String> {
        let project = self
            .app
            .state::<AppState>()
            .project_service
            .lock()
            .map_err(|e| e.to_string())?
            .add_project(path)?;
        let _ = self.app.emit(PROJECTS_CHANGED_EVENT, serde_json::json!({ "project_id": project.id }));
        Ok(project)
    }

    fn rename_project(&self, id: &str, name: &str) -> Result<project_service::Project, String> {
        let project = super::projects::rename_project_folder(&self.app, id, name)?;
        let _ = self.app.emit(PROJECTS_CHANGED_EVENT, serde_json::json!({ "project_id": project.id }));
        Ok(project)
    }

    /// Logged like the app's own operations, and the window refreshes the project.
    fn on_changed(&self, project: &project_service::Project, action: &str, summary: &str) {
        append_project_log(&project.id, &project.name, action, &format!("{}: {} (MCP)", project.name, summary));
        let _ = self
            .app
            .emit(REPO_CHANGED_EVENT, serde_json::json!({ "project_id": project.id }));
    }
}

/// Tries this many times at launch, this far apart, before reporting the port as taken.
const LAUNCH_ATTEMPTS: u32 = 15;
const LAUNCH_RETRY: std::time::Duration = std::time::Duration::from_secs(2);

/// Starts the server when the app opens. Its port may still be held for a moment, say by the copy
/// an update just replaced, so a failure is retried for a while before it is logged.
pub(crate) fn start_mcp_at_launch(app: &tauri::AppHandle) {
    for attempt in 1..=LAUNCH_ATTEMPTS {
        if start_mcp(app, attempt == LAUNCH_ATTEMPTS) {
            return;
        }
        std::thread::sleep(LAUNCH_RETRY);
        if !still_failing(app) {
            return;
        }
    }
}

/// Whether the server is still down after failing to start; the settings may have started (or
/// turned off) the server meanwhile.
fn still_failing(app: &tauri::AppHandle) -> bool {
    let state = app.state::<AppState>();
    let failing = state.mcp.lock().is_ok_and(|runtime| runtime.server.is_none() && runtime.error.is_some());
    failing
}

pub(crate) fn restart_mcp(app: &tauri::AppHandle) {
    start_mcp(app, true);
}

/// (Re)starts the server as the settings say; false when it should run but could not start.
/// `report` logs that failure.
fn start_mcp(app: &tauri::AppHandle, report: bool) -> bool {
    let state = app.state::<AppState>();
    let (enabled, port) = state
        .settings
        .lock()
        .map(|s| (s.mcp_enabled, s.mcp_port))
        .unwrap_or((false, settings::DEFAULT_MCP_PORT));
    let Ok(mut runtime) = state.mcp.lock() else {
        return true;
    };
    let was_running = runtime.server.is_some();
    if let Some(server) = runtime.server.take() {
        server.stop();
    }
    runtime.error = None;
    if !enabled {
        if was_running {
            crate::logs::app_log("info", "mcp.stop", "");
        }
        return true;
    }
    let host: Arc<dyn mcp::McpHost> = Arc::new(AppHost { app: app.clone() });
    match mcp::McpServer::start(port, host) {
        Ok(server) => {
            runtime.server = Some(server);
            crate::logs::app_log("info", "mcp.start", &mcp::endpoint(port));
            true
        }
        Err(error) => {
            if report {
                crate::logs::app_log("error", "mcp.start", &format!("port {port}: {error}"));
            }
            runtime.error = Some(error);
            false
        }
    }
}

pub(crate) fn mcp_status(state: &AppState) -> McpStatus {
    let (enabled, port) = state
        .settings
        .lock()
        .map(|s| (s.mcp_enabled, s.mcp_port))
        .unwrap_or((false, settings::DEFAULT_MCP_PORT));
    let (running, error) = state
        .mcp
        .lock()
        .map(|runtime| (runtime.server.is_some(), runtime.error.clone()))
        .unwrap_or((false, None));
    McpStatus {
        enabled,
        port,
        running,
        error,
        url: mcp::endpoint(port),
        exe_path: mcp::exe_path(),
    }
}

#[tauri::command]
pub(crate) fn get_mcp_status(state: tauri::State<AppState>) -> McpStatus {
    mcp_status(&state)
}

#[tauri::command]
pub(crate) async fn set_mcp_config(app: tauri::AppHandle, enabled: bool, port: u16) -> Result<McpStatus, String> {
    if port < 1024 {
        return Err("INVALID_PORT".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        update_settings(&state, |settings| {
            settings.mcp_enabled = enabled;
            settings.mcp_port = port;
        })?;
        restart_mcp(&app);
        Ok(mcp_status(&state))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn current_endpoint(state: &AppState) -> String {
    let port = state.settings.lock().map(|s| s.mcp_port).unwrap_or(settings::DEFAULT_MCP_PORT);
    mcp::endpoint(port)
}

/// Whether Claude Code is installed and already set up for this server.
#[tauri::command]
pub(crate) async fn get_claude_code_status(state: tauri::State<'_, AppState>) -> Result<crate::claude_code::ClaudeCodeStatus, String> {
    let url = current_endpoint(&state);
    tauri::async_runtime::spawn_blocking(move || crate::claude_code::status(&url)).await.map_err(|e| e.to_string())
}

/// Sets Claude Code up for this server in every folder (user scope), as the command shown below it would.
#[tauri::command]
pub(crate) async fn connect_claude_code(state: tauri::State<'_, AppState>) -> Result<crate::claude_code::ClaudeCodeStatus, String> {
    let url = current_endpoint(&state);
    let result = tauri::async_runtime::spawn_blocking(move || crate::claude_code::connect(&url))
        .await
        .map_err(|e| e.to_string())?;
    crate::logs::log_outcome("mcp.claude_code", "user scope", result)
}

/// The tools agents see, as `tools/list` returns them (names, parameters, read-only or not).
#[tauri::command]
pub(crate) fn get_mcp_tools() -> serde_json::Value {
    mcp::tool_catalog()
}

/// "Try it" on the settings page: runs a read-only tool exactly as an agent would and returns its
/// answer. Works whether or not the server is switched on.
#[tauri::command]
pub(crate) async fn try_mcp_tool(app: tauri::AppHandle, name: String, args: serde_json::Value) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || mcp::try_read_only_tool(&AppHost { app }, &name, &args))
        .await
        .map_err(|e| e.to_string())?
}

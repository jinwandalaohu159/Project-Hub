//! Bringing cloud repositories to this computer: the folder they go in, which ones already have a
//! local project, and the import itself.

use super::account::require_token;
use super::preferences::update_settings;
use super::projects::{add_project, with_projects, AddedProject};
use crate::cloud_import::{self, ImportDirView};
use crate::github::RepoRef;
use crate::logs::log_outcome;
use crate::AppState;
use git_service::GitService;
use std::collections::HashMap;

#[tauri::command]
pub(crate) fn get_cloud_import_dir(state: tauri::State<AppState>) -> Result<ImportDirView, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?;
    Ok(cloud_import::import_dir(&settings))
}

/// Chooses the folder; None goes back to the default for this computer.
#[tauri::command]
pub(crate) fn set_cloud_import_dir(path: Option<String>, state: tauri::State<AppState>) -> Result<ImportDirView, String> {
    let path = path.map(|path| path.trim().to_string()).filter(|path| !path.is_empty());
    let (_, settings) = update_settings(&state, |settings| settings.cloud_import_dir = path)?;
    Ok(cloud_import::import_dir(&settings))
}

#[tauri::command]
pub(crate) async fn cloud_local_links(app: tauri::AppHandle) -> Result<HashMap<String, String>, String> {
    let projects = with_projects(app, |service| Ok(service.list_projects())).await?;
    tauri::async_runtime::spawn_blocking(move || cloud_import::local_links(&GitService::new(), &projects))
        .await
        .map_err(|e| e.to_string())
}

/// Copies `owner/name` with all its records into `parent/folder` and adds it as a local project.
#[tauri::command]
pub(crate) async fn import_cloud_repo(
    app: tauri::AppHandle,
    owner: String,
    name: String,
    parent: String,
    folder: String,
) -> Result<AddedProject, String> {
    let repo = RepoRef { owner, name };
    let detail = format!("{} -> {parent} / {folder}", repo.full_name());
    let result = async {
        let target = cloud_import::target_folder(&parent, &folder)?;
        let path = target.to_string_lossy().into_owned();
        tauri::async_runtime::spawn_blocking(move || {
            GitService::new().clone_into(&repo.clone_url(), &target, Some(&require_token()?))
        })
        .await
        .map_err(|e| e.to_string())??;
        add_project(app, path).await
    }
    .await;
    log_outcome("cloud.import", &detail, result)
}

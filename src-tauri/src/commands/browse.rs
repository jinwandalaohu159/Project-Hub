//! The cloud view: the signed-in account's repositories, their versions, records and files.

use super::account::require_token;
use super::projects::with_projects;
use crate::github::browse::{self, CloudFile, CloudRepo, CloudTree, CommitPage, RepoOverview};
use crate::github::RepoRef;
use crate::logs::log_outcome;
use crate::AppState;
use serde::Serialize;

fn signed_in_login(state: &AppState) -> Option<String> {
    state.settings.lock().ok()?.github.as_ref().map(|account| account.login.clone())
}

async fn blocking<T: Send + 'static>(task: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task).await.map_err(|e| e.to_string())?
}

/// The list as last loaded for the signed-in account, shown while the fresh one loads.
#[tauri::command]
pub(crate) fn cloud_saved_repos(state: tauri::State<AppState>) -> Option<Vec<CloudRepo>> {
    browse::saved_repos(&signed_in_login(&state)?)
}

#[tauri::command]
pub(crate) async fn cloud_list_repos(state: tauri::State<'_, AppState>) -> Result<Vec<CloudRepo>, String> {
    let login = signed_in_login(&state);
    blocking(move || {
        let repos = browse::list_repos(&require_token()?)?;
        if let Some(login) = login {
            browse::save_repos(&login, &repos);
        }
        Ok(repos)
    })
    .await
}

#[tauri::command]
pub(crate) async fn cloud_repo_overview(owner: String, name: String, branch: Option<String>) -> Result<RepoOverview, String> {
    blocking(move || browse::repo_overview(&require_token()?, &owner, &name, branch.as_deref())).await
}

#[tauri::command]
pub(crate) async fn cloud_records(owner: String, name: String, branch: String, after: Option<String>) -> Result<CommitPage, String> {
    blocking(move || browse::records(&require_token()?, &owner, &name, &branch, after.as_deref())).await
}

#[tauri::command]
pub(crate) async fn cloud_tree(owner: String, name: String, commit: String) -> Result<CloudTree, String> {
    blocking(move || browse::tree(&require_token()?, &owner, &name, &commit)).await
}

#[tauri::command]
pub(crate) async fn cloud_file(owner: String, name: String, sha: String) -> Result<CloudFile, String> {
    blocking(move || browse::file(&require_token()?, &owner, &name, &sha)).await
}

/// Creates a repository for the signed-in account; it joins the list kept on disk at once.
#[tauri::command]
pub(crate) async fn cloud_create_repo(
    state: tauri::State<'_, AppState>,
    name: String,
    description: String,
    private: bool,
    readme: bool,
) -> Result<CloudRepo, String> {
    let login = signed_in_login(&state);
    let detail = name.clone();
    let result = blocking(move || {
        let repo = browse::create_repo(&require_token()?, &name, &description, private, readme)?;
        if let Some(login) = login {
            browse::saved_repo_created(&login, &repo);
        }
        Ok(repo)
    })
    .await;
    log_outcome("cloud.create", &detail, result)
}

#[derive(Serialize)]
pub(crate) struct RenamedRepo {
    repo: CloudRepo,
    /// Local projects now pointed at the new address.
    relinked: Vec<String>,
}

/// Renames `owner/name` on GitHub; its local projects follow (see cloud_import::rename_repo).
#[tauri::command]
pub(crate) async fn cloud_rename_repo(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    owner: String,
    name: String,
    new_name: String,
) -> Result<RenamedRepo, String> {
    let login = signed_in_login(&state);
    let old = RepoRef { owner, name };
    let detail = format!("{} -> {new_name}", old.full_name());
    let projects = with_projects(app, |service| Ok(service.list_projects())).await?;
    let result = blocking(move || {
        let (repo, relinked) = crate::cloud_import::rename_repo(&require_token()?, login.as_deref(), &projects, &old, &new_name)?;
        Ok(RenamedRepo { repo, relinked })
    })
    .await;
    log_outcome("cloud.rename", &detail, result)
}

//! The cloud view: the signed-in account's repositories, their versions, records and files.

use super::account::require_token;
use crate::github::browse::{self, CloudFile, CloudRepo, CloudTree, CommitPage, RepoOverview};
use crate::AppState;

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

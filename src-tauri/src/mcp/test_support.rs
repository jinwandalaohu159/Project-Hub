//! A test host backed by a throwaway repository, shared by the MCP tests.

use super::protocol::handle_message;
use super::McpHost;
use crate::settings::AppSettings;
use git_service::Identity;
use project_service::Project;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;

pub(crate) struct TestHost {
    projects: Mutex<Vec<Project>>,
    /// Titles of the records tools saved.
    pub(crate) saved: Mutex<Vec<String>>,
    /// Every change tools reported, as (action, summary).
    pub(crate) changes: Mutex<Vec<(String, String)>>,
}

impl McpHost for TestHost {
    fn projects(&self) -> Vec<Project> {
        self.projects.lock().unwrap().clone()
    }
    fn identity(&self) -> Option<Identity> {
        Some(Identity { name: "Agent".into(), email: "agent@example.com".into() })
    }
    fn settings(&self) -> AppSettings {
        AppSettings::default()
    }
    fn add_project(&self, path: &str) -> Result<Project, String> {
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let project = test_project(&format!("p{}", self.projects.lock().unwrap().len() + 1), &name, path);
        self.projects.lock().unwrap().push(project.clone());
        Ok(project)
    }
    fn rename_project(&self, id: &str, name: &str) -> Result<Project, String> {
        let mut projects = self.projects.lock().unwrap();
        let project = projects.iter_mut().find(|p| p.id == id).ok_or("PROJECT_NOT_FOUND")?;
        let renamed = project_service::rename_folder(std::path::Path::new(&project.path), name)?;
        project.path = renamed.to_string_lossy().into_owned();
        project.name = name.to_string();
        Ok(project.clone())
    }
    fn on_changed(&self, _project: &Project, action: &str, summary: &str) {
        if action == "save.create" {
            self.saved.lock().unwrap().push(summary.to_string());
        }
        self.changes.lock().unwrap().push((action.to_string(), summary.to_string()));
    }
}

fn git(path: &Path, args: &[&str]) {
    std::process::Command::new("git").args(args).current_dir(path).output().unwrap();
}

pub(crate) fn host_with_repo() -> (TestHost, tempfile::TempDir) {
    let dir = tempfile::TempDir::new().unwrap();
    git(dir.path(), &["init"]);
    git(dir.path(), &["config", "user.email", "t@t.com"]);
    git(dir.path(), &["config", "user.name", "T"]);
    std::fs::write(dir.path().join("a.txt"), "one").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-m", "init"]);
    let project = test_project("p1", "Demo", &dir.path().to_string_lossy());
    (TestHost { projects: Mutex::new(vec![project]), saved: Mutex::new(vec![]), changes: Mutex::new(vec![]) }, dir)
}

fn test_project(id: &str, name: &str, path: &str) -> Project {
    Project {
        id: id.into(),
        name: name.into(),
        path: path.into(),
        is_git_repo: true,
        added_at: chrono::Utc::now(),
        missing: false,
    }
}

/// The text a tool answered with.
pub(crate) fn text(response: &Value) -> String {
    response["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

pub(crate) fn call(host: &TestHost, name: &str, args: Value) -> Value {
    handle_message(
        host,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }),
    )
    .unwrap()
}

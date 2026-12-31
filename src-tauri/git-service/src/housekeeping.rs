//! Git's routine upkeep, kept off the user's path.
//!
//! - Clean-up (packing loose objects): every foreground git call disables the automatic one (see
//!   `command.rs`), since on a large history it can repack for many seconds right after a save.
//! - The commit-graph: without it, listing records (`log --date-order`) and counting them walk the
//!   whole history every time. Git only writes one during a clean-up, which small or freshly
//!   imported repositories may not reach for a long time.
//!
//! Both run in the background at low priority, at most one job at a time per repository.

use crate::command::hidden_command;
#[cfg(windows)]
use crate::command::CREATE_NO_WINDOW;
use crate::GitService;
use std::collections::HashSet;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x00004000;

impl GitService {
    /// After a save: `maintenance run --auto` (or `gc --auto` on older git), where git decides
    /// whether anything needs doing, then the commit-graph brought up to date (incrementally).
    pub(crate) fn schedule_housekeeping(&self, repo_path: &str) {
        run_in_background(repo_path, |repo| {
            if !run_background_git(repo, &["maintenance", "run", "--auto", "--quiet"]) {
                run_background_git(repo, &["gc", "--auto", "--quiet"]);
            }
            write_commit_graph(repo);
        });
    }

    /// Gives a repository without a commit-graph one, in the background; asked at most once per
    /// repository while the app runs, so a repository git cannot write one for is not retried.
    pub(crate) fn ensure_commit_graph(&self, repo_path: &str) {
        if has_commit_graph(Path::new(repo_path)) {
            return;
        }
        static ASKED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
        let first_time = ASKED
            .get_or_init(|| Mutex::new(HashSet::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(repo_key(repo_path));
        if first_time {
            run_in_background(repo_path, write_commit_graph);
        }
    }
}

/// Whether the repository already has a commit-graph. Only a plain `.git` folder is looked into;
/// anything else (worktrees, submodules) is left to git's own upkeep.
fn has_commit_graph(repo: &Path) -> bool {
    let info = repo.join(".git").join("objects").join("info");
    !info.parent().is_some_and(Path::is_dir)
        || info.join("commit-graph").is_file()
        || info.join("commit-graphs").join("commit-graph-chain").is_file()
}

fn write_commit_graph(repo: &str) {
    // Split: each run only adds the records written since the last one.
    run_background_git(repo, &["commit-graph", "write", "--reachable", "--split"]);
}

pub(crate) fn repo_key(repo_path: &str) -> String {
    repo_path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Runs `job` on a background thread unless one is already running for the repository.
fn run_in_background(repo_path: &str, job: fn(&str)) {
    // Test repositories are deleted right away; a job still running there would only get in the way.
    if cfg!(test) {
        return;
    }
    static RUNNING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let key = repo_key(repo_path);
    let running = RUNNING.get_or_init(|| Mutex::new(HashSet::new()));
    if !running
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(key.clone())
    {
        return;
    }
    let repo = repo_path.to_string();
    std::thread::spawn(move || {
        job(&repo);
        running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&key);
    });
}

fn run_background_git(repo: &str, args: &[&str]) -> bool {
    let mut command = hidden_command("git");
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    command
        .args(["-c", "safe.directory=*", "-c", "gc.autoDetach=false", "-c", "maintenance.autoDetach=false"])
        .args(args)
        .current_dir(repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

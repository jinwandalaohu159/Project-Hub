//! Save records: saving, the checkpoint refs that keep later records listed, and restoring.

use crate::refs::ref_segment;
use crate::{CommitLog, GitService, RestoreOutcome, SaveOutcome, SaveScope, VersioningOutcome, SAVE_PARTIAL_DURING_MERGE};
use std::path::Path;
use chrono::{DateTime, Utc};

pub(crate) const DEFAULT_AUTHOR_NAME: &str = "Project Hub";
pub(crate) const DEFAULT_AUTHOR_EMAIL: &str = "project-hub@local";
pub(crate) const LOG_FIELD_SEP: char = '\u{1f}';
pub(crate) const LOG_RECORD_SEP: char = '\u{1e}';

impl GitService {
    pub fn stash(&self, repo_path: &str) -> Result<(), String> {
        self.run_git(repo_path, &["stash"])?;
        Ok(())
    }

    pub fn stash_pop(&self, repo_path: &str) -> Result<(), String> {
        self.run_git(repo_path, &["stash", "pop"])?;
        Ok(())
    }

    pub fn discard_changes(&self, repo_path: &str) -> Result<(), String> {
        lock_repo!(repo_path);
        // Keep an invisible safety copy so discarded work can still be recovered by hand.
        if let Ok(branch) = self.get_current_branch(repo_path) {
            if !branch.is_empty() {
                if let Ok(Some(snapshot)) =
                    self.snapshot_worktree(repo_path, "Project Hub discarded changes")
                {
                    let _ = self.archive_commit(repo_path, &branch, &snapshot);
                }
            }
        }
        self.run_git(repo_path, &["reset", "--hard", "HEAD"])?;
        self.run_git(repo_path, &["clean", "-fd"])?;
        Ok(())
    }

    pub fn add_files(&self, repo_path: &str, paths: &[&str]) -> Result<(), String> {
        let mut args = vec!["add"];
        args.extend(paths);
        self.run_git(repo_path, &args)?;
        Ok(())
    }

    pub fn add_all(&self, repo_path: &str) -> Result<(), String> {
        self.ensure_default_ignores(repo_path)?;
        self.run_git(repo_path, &["add", "--all"])?;
        Ok(())
    }

    pub(crate) fn add_all_with_empty_dir_markers(&self, repo_path: &str) -> Result<(), String> {
        self.ensure_default_ignores(repo_path)?;
        self.sync_empty_dir_markers(repo_path)?;
        self.run_git(repo_path, &["add", "--all"])?;
        Ok(())
    }

    pub fn unstage_files(&self, repo_path: &str, paths: &[&str]) -> Result<(), String> {
        let mut args = vec!["reset", "HEAD"];
        args.extend(paths);
        self.run_git(repo_path, &args)?;
        Ok(())
    }

    pub fn commit(&self, repo_path: &str, message: &str) -> Result<(), String> {
        self.ensure_commit_identity(repo_path)?;
        self.run_git(repo_path, &["commit", "-m", message])?;
        Ok(())
    }

    /// Falls back to a neutral identity only when neither the app settings nor git config provide one.
    pub(crate) fn ensure_commit_identity(&self, repo_path: &str) -> Result<(), String> {
        let has_name = self
            .identity
            .as_ref()
            .is_some_and(|id| !id.name.trim().is_empty());
        let has_email = self
            .identity
            .as_ref()
            .is_some_and(|id| !id.email.trim().is_empty());

        if !has_email {
            let email_missing = self
                .run_git(repo_path, &["config", "--get", "user.email"])
                .map(|email| email.trim().is_empty())
                .unwrap_or(true);
            if email_missing {
                self.run_git(repo_path, &["config", "user.email", DEFAULT_AUTHOR_EMAIL])?;
            }
        }

        if !has_name {
            let name_missing = self
                .run_git(repo_path, &["config", "--get", "user.name"])
                .map(|name| name.trim().is_empty())
                .unwrap_or(true);
            if name_missing {
                self.run_git(repo_path, &["config", "user.name", DEFAULT_AUTHOR_NAME])?;
            }
        }

        Ok(())
    }

    /// Saves every unsaved change as a new record.
    pub fn save_version(&self, repo_path: &str, message: &str) -> Result<(), String> {
        self.save_changes(repo_path, message, &SaveScope::All).map(drop)
    }

    /// Saves the unsaved changes `scope` picks as a new record; the others stay unsaved.
    pub fn save_changes(&self, repo_path: &str, message: &str, scope: &SaveScope) -> Result<SaveOutcome, String> {
        let result = self.save_changes_locked(repo_path, message, scope);
        if result.as_ref().is_ok_and(|outcome| outcome.recorded) {
            self.schedule_housekeeping(repo_path);
        }
        result
    }

    fn save_changes_locked(&self, repo_path: &str, message: &str, scope: &SaveScope) -> Result<SaveOutcome, String> {
        lock_repo!(repo_path);
        // A merge (or another git operation) half-way through is finished by saving everything:
        // part of it would record the merge without the rest, or drop the merge altogether.
        if *scope != SaveScope::All && self.operation_in_progress(repo_path)? {
            return Err(SAVE_PARTIAL_DURING_MERGE.to_string());
        }
        let unmatched = match scope {
            // Empty folders are part of every save, not only of saves without other changes.
            SaveScope::All => {
                self.add_all_with_empty_dir_markers(repo_path)?;
                Vec::new()
            }
            SaveScope::Only(paths) => {
                self.ensure_default_ignores(repo_path)?;
                self.sync_empty_dir_markers(repo_path)?;
                let picked = self.pick_changes(repo_path, paths)?;
                // Only the picked changes are staged, whatever was staged before.
                self.unstage(repo_path, None)?;
                self.with_pathspecs(repo_path, &["add", "--all"], &picked.pathspecs)?;
                picked.unmatched
            }
            SaveScope::Except(paths) => {
                self.ensure_default_ignores(repo_path)?;
                self.sync_empty_dir_markers(repo_path)?;
                // Picked before staging: git lists a new folder as one entry only while it is unstaged.
                let picked = self.pick_changes(repo_path, paths)?;
                self.run_git(repo_path, &["add", "--all"])?;
                self.unstage(repo_path, Some(&picked.pathspecs))?;
                picked.unmatched
            }
        };
        let recorded = self.has_staged_changes(repo_path)?;
        if recorded {
            self.commit(repo_path, message)?;
        }
        Ok(SaveOutcome { recorded, unmatched })
    }

    /// Whether a merge, cherry-pick or revert is waiting for its result to be saved.
    fn operation_in_progress(&self, repo_path: &str) -> Result<bool, String> {
        let git_dir = self.git_dir(repo_path)?;
        Ok(["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"]
            .iter()
            .any(|name| git_dir.join(name).is_file()))
    }

    /// Puts staged changes back as they are in the current record: all of them, or those `pathspecs` name.
    fn unstage(&self, repo_path: &str, pathspecs: Option<&[String]>) -> Result<(), String> {
        match (pathspecs, self.has_commits(repo_path)) {
            (None, true) => self.run_git(repo_path, &["reset", "-q"]).map(drop),
            (None, false) => self.run_git(repo_path, &["read-tree", "--empty"]).map(drop),
            (Some(specs), true) => self.with_pathspecs(repo_path, &["reset", "-q"], specs),
            (Some(specs), false) => {
                self.with_pathspecs(repo_path, &["rm", "--cached", "-r", "-q", "--ignore-unmatch"], specs)
            }
        }
    }

    /// Runs `args` on exactly the paths `pathspecs` lists, however many and whatever their names.
    fn with_pathspecs(&self, repo_path: &str, args: &[&str], pathspecs: &[String]) -> Result<(), String> {
        if pathspecs.is_empty() {
            return Ok(());
        }
        let mut args = args.to_vec();
        args.extend(["--pathspec-from-file=-", "--pathspec-file-nul"]);
        let input: String = pathspecs.iter().map(|spec| format!("{spec}\0")).collect();
        self.run_git_with_input(repo_path, &args, &[("GIT_LITERAL_PATHSPECS", "1")], &input)
            .map(drop)
    }

    pub(crate) fn has_staged_changes(&self, repo_path: &str) -> Result<bool, String> {
        let output = self.run_git(repo_path, &["diff", "--cached", "--name-only"])?;
        Ok(!output.trim().is_empty())
    }

    pub(crate) fn checkpoint_ref_prefix(&self, branch_name: &str) -> String {
        format!("refs/project-hub/checkpoints/{}/", ref_segment(branch_name))
    }

    pub(crate) fn checkpoint_ref(&self, branch_name: &str, commit_hash: &str) -> String {
        format!("{}{}", self.checkpoint_ref_prefix(branch_name), commit_hash)
    }

    /// Keeps both the current record and `target` listed, in one git call.
    pub(crate) fn preserve_head_and(&self, repo_path: &str, branch_name: &str, target: &str) -> Result<(), String> {
        let head = self.run_git(repo_path, &["rev-parse", "HEAD"])?;
        let head = head.trim();
        let mut input = format!("update {} {}\n", self.checkpoint_ref(branch_name, head), head);
        if target != head {
            input.push_str(&format!("update {} {}\n", self.checkpoint_ref(branch_name, target), target));
        }
        self.run_git_with_input(repo_path, &["update-ref", "--stdin"], &[], &input)?;
        Ok(())
    }

    pub(crate) fn checkpoint_refs_for_branch(
        &self,
        repo_path: &str,
        branch_name: &str,
    ) -> Result<Vec<String>, String> {
        let prefix = self.checkpoint_ref_prefix(branch_name);
        let output = self.run_git(repo_path, &["for-each-ref", "--format=%(refname)", &prefix])?;
        Ok(output
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToString::to_string)
            .collect())
    }

    /// The current version's newest `count` records, the restored-from ones included. One git call:
    /// the record HEAD is on is marked by git's own decoration rather than looked up separately.
    pub fn get_log(&self, repo_path: &str, count: usize) -> Result<Vec<CommitLog>, String> {
        let current_branch = self.get_current_branch(repo_path).unwrap_or_default();
        // A glob keeps the command line short however many records were restored.
        let checkpoints = if current_branch.trim().is_empty() {
            None
        } else {
            Some(format!("--glob={}*", self.checkpoint_ref_prefix(&current_branch)))
        };

        let limit = format!("-{}", count);
        let mut args = vec![
            "log".to_string(),
            limit,
            "--date-order".to_string(),
            // Only HEAD decorates a record, so %D is "HEAD" (or "HEAD -> branch") on the current one.
            "--decorate-refs=HEAD".to_string(),
            "--format=%H%x1f%an%x1f%aI%x1f%D%x1f%s%x1f%b%x1e".to_string(),
            "HEAD".to_string(),
        ];
        args.extend(checkpoints);
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = self.run_git(repo_path, &arg_refs)?;
        // `--date-order` walks the whole history unless git has a commit-graph.
        self.ensure_commit_graph(repo_path);
        let mut logs = Vec::new();
        for record in output.split(LOG_RECORD_SEP) {
            let record = record.trim_start_matches(['\n', '\r']);
            if record.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = record.splitn(6, LOG_FIELD_SEP).collect();
            if parts.len() < 5 {
                continue;
            }
            let time = DateTime::parse_from_rfc3339(parts[2].trim())
                .ok()
                .map(|dt| dt.with_timezone(&Utc));
            logs.push(CommitLog {
                hash: parts[0].trim().to_string(),
                author: parts[1].trim().to_string(),
                time,
                message: parts[4].trim().to_string(),
                body: parts.get(5).map(|s| s.trim().to_string()).unwrap_or_default(),
                is_current: decorated_as_head(parts[3]),
            });
        }
        Ok(logs)
    }

    pub fn restore_commit(&self, repo_path: &str, commit_hash: &str) -> Result<RestoreOutcome, String> {
        let commit_spec = format!("{}^{{commit}}", commit_hash);
        let target_commit = self.run_git(repo_path, &["rev-parse", "--verify", &commit_spec])?;
        let target_commit = target_commit.trim().to_string();
        let current_branch = self.require_current_branch(repo_path)?;
        lock_repo!(repo_path);

        // Ignored local files (e.g. .env.local) that the target record tracks would be overwritten.
        let at_risk = self.ignored_paths_tracked_in(repo_path, &target_commit)?;
        let dirty = self.has_unsaved_changes(repo_path)?;
        let draft_saved = if dirty || !at_risk.is_empty() {
            self.save_draft_unlocked(repo_path, &at_risk)?
        } else {
            false
        };

        self.preserve_head_and(repo_path, &current_branch, &target_commit)?;
        self.run_git(repo_path, &["reset", "--hard", &target_commit])?;
        // A clean working tree has no untracked files for `clean` to remove.
        if dirty {
            self.run_git(repo_path, &["clean", "-fd"])?;
        }
        Ok(RestoreOutcome { draft_saved })
    }

    pub fn init_repo(&self, repo_path: &str) -> Result<(), String> {
        self.ensure_versioned(repo_path).map(|_| ())
    }

    /// Every folder handed to Project Hub is version-managed: create the repository and/or the
    /// first record when missing. Does nothing for a folder that is already set up.
    pub fn ensure_versioned(&self, repo_path: &str) -> Result<VersioningOutcome, String> {
        if !Path::new(repo_path).is_dir() {
            return Err(format!("PROJECT_FOLDER_MISSING:{repo_path}"));
        }
        let initialized = !self.is_git_repo(repo_path);
        if initialized {
            self.run_git(repo_path, &["init"])?;
        }
        let initial_version = self.ensure_initial_version(repo_path)?;
        Ok(VersioningOutcome {
            initialized,
            initial_version,
        })
    }

    pub fn has_commits(&self, repo_path: &str) -> bool {
        self.resolve_commit(repo_path, "HEAD").is_some()
    }

    /// A repository without any record (an interrupted setup, `git init` by another tool) has no
    /// version to show or branch from; give it the same empty first record a new project gets.
    /// Returns true when the record was created.
    pub fn ensure_initial_version(&self, repo_path: &str) -> Result<bool, String> {
        if !self.is_git_repo(repo_path) || self.has_commits(repo_path) {
            return Ok(false);
        }
        lock_repo!(repo_path);
        self.ensure_default_ignores(repo_path)?;
        self.ensure_commit_identity(repo_path)?;
        self.run_git(
            repo_path,
            &["commit", "--allow-empty", "-m", "Initial version"],
        )?;
        Ok(true)
    }
}

/// Whether a record's `%D` decorations (with only HEAD let through) say HEAD is on it.
fn decorated_as_head(decorations: &str) -> bool {
    decorations
        .split(", ")
        .map(str::trim)
        .any(|decoration| decoration == "HEAD" || decoration.starts_with("HEAD -> "))
}

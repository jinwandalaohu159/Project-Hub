//! Where HEAD points, read from the repository's own files instead of asking git.
//!
//! Every view asks for the current version, and on Windows each git process costs tens of
//! milliseconds, so the common case (a `.git` folder or a `.git` file naming one) is read directly.
//! Anything unusual returns `None` and callers ask git instead.

use crate::GitService;
use std::fs;
use std::path::{Path, PathBuf};

/// What HEAD names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Head {
    /// On a version (branch): its name without `refs/heads/`. It may have no record yet.
    Branch(String),
    /// Not on a version: HEAD names a commit directly.
    Detached(String),
}

impl GitService {
    /// HEAD as the repository at `repo_path` stores it, or `None` when it cannot be read that way.
    pub(crate) fn read_head(&self, repo_path: &str) -> Option<Head> {
        let content = fs::read_to_string(head_file(Path::new(repo_path))?).ok()?;
        parse_head(&content)
    }
}

/// The HEAD file of the repository whose top folder is `repo`; `None` when `repo` has no `.git` of
/// its own (e.g. a folder inside a repository), which git resolves better.
fn head_file(repo: &Path) -> Option<PathBuf> {
    let dot_git = repo.join(".git");
    if fs::metadata(&dot_git).ok()?.is_dir() {
        return Some(dot_git.join("HEAD"));
    }
    // Linked worktrees and submodules: `.git` is a file naming the real git folder.
    let pointer = fs::read_to_string(&dot_git).ok()?;
    let target = pointer.lines().find_map(|line| line.strip_prefix("gitdir:"))?.trim();
    let dir = Path::new(target);
    Some(if dir.is_absolute() { dir.to_path_buf() } else { repo.join(dir) }.join("HEAD"))
}

fn parse_head(content: &str) -> Option<Head> {
    let content = content.trim();
    if let Some(target) = content.strip_prefix("ref:") {
        // Branch names never start with '.': the reftable format keeps the placeholder
        // "refs/heads/.invalid" here, and git knows the real HEAD. A symbolic HEAD outside
        // refs/heads/ is left to git as well.
        return target
            .trim()
            .strip_prefix("refs/heads/")
            .filter(|name| !name.is_empty() && !name.starts_with('.'))
            .map(|name| Head::Branch(name.to_string()));
    }
    let is_hash = matches!(content.len(), 40 | 64) && content.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_hash.then(|| Head::Detached(content.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_branches_and_detached_heads_and_leaves_the_rest_to_git() {
        assert_eq!(parse_head("ref: refs/heads/main\n"), Some(Head::Branch("main".into())));
        assert_eq!(parse_head("ref: refs/heads/feature/x"), Some(Head::Branch("feature/x".into())));
        let hash = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(parse_head(&format!("{hash}\n")), Some(Head::Detached(hash.into())));
        // Reftable placeholder, refs outside refs/heads/, garbage: git decides.
        assert_eq!(parse_head("ref: refs/heads/.invalid"), None);
        assert_eq!(parse_head("ref: refs/remotes/origin/main"), None);
        assert_eq!(parse_head("not a head"), None);
    }
}

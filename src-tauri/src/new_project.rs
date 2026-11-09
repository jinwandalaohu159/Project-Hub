//! Starting a project from nothing, the same for the app and for agents: an empty folder with
//! version management on and, if asked for, a README saved as its first record of content.

use git_service::GitService;
use std::path::{Path, PathBuf};

/// Title of the record the README is saved in.
const README_RECORD: &str = "Add README";

/// Makes `parent/name` and sets it up; `readme`: write one with this description (may be empty).
/// The folder is removed again when anything fails, so nothing is left half made. Adding it to the
/// project list is the caller's, with `discard` to undo this when that fails.
pub fn start(git: &GitService, parent: &Path, name: &str, readme: Option<&str>) -> Result<PathBuf, String> {
    let folder = project_service::create_folder(parent, name)?;
    let path = folder.to_string_lossy().into_owned();
    let set_up = (|| {
        if let Some(description) = readme {
            project_service::write_readme(&folder, description)?;
        }
        git.ensure_versioned(&path)?;
        if readme.is_some() {
            git.save_version(&path, README_RECORD)?;
        }
        Ok(())
    })();
    match set_up {
        Ok(()) => Ok(folder),
        Err(error) => {
            discard(&folder);
            Err(error)
        }
    }
}

/// Removes a folder `start` made.
pub fn discard(folder: &Path) {
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_project_starts_clean_with_its_readme_saved() {
        let root = tempfile::TempDir::new().unwrap();
        let git = GitService::with_identity(Some(git_service::Identity { name: "T".into(), email: "t@t.com".into() }));
        let folder = start(&git, root.path(), "site", Some("A small site.")).unwrap();
        let path = folder.to_string_lossy().into_owned();
        assert!(folder.join("README.md").is_file());
        assert!(!git.has_unsaved_changes(&path).unwrap());

        let bare = start(&git, root.path(), "bare", None).unwrap();
        assert!(!bare.join("README.md").exists());
        assert!(bare.join(".git").is_dir());
        assert!(start(&git, root.path(), "site", None).unwrap_err().starts_with("FOLDER_EXISTS"));
    }
}

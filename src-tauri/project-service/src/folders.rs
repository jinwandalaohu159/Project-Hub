//! Project folders, the same way on every system: names no system accepts are refused, a new folder
//! never takes over an existing one, and renaming in place lets a change of letter case only go
//! through and gives a folder another program briefly holds on Windows (an indexer, a virus scan) a
//! few more tries before it counts as busy.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// `name` trimmed, if it can be a folder name everywhere (Windows is the strictest).
pub fn check_folder_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("NAME_EMPTY".to_string());
    }
    if name == "." || name == ".." || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err("NAME_INVALID_CHARS".to_string());
    }
    Ok(name)
}

/// Makes the empty folder `parent/name` (and `parent` when it is not there yet) and returns its path.
pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let target = parent.join(check_folder_name(name)?);
    if target.exists() {
        return Err(format!("FOLDER_EXISTS:{}", target.display()));
    }
    fs::create_dir_all(&target).map_err(|error| format!("FILE_ERROR:{error}"))?;
    Ok(target)
}

/// Writes a README into the new project `dir`: its name as the heading, then `description`.
pub fn write_readme(dir: &Path, description: &str) -> Result<(), String> {
    let name = dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let description = description.trim();
    let text = if description.is_empty() { format!("# {name}\n") } else { format!("# {name}\n\n{description}\n") };
    fs::write(dir.join("README.md"), text).map_err(|error| format!("FILE_ERROR:{error}"))
}

/// Gives `dir` the name `name` in the same parent folder and returns its new path.
pub fn rename_folder(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let name = check_folder_name(name)?;
    let parent = dir.parent().ok_or_else(|| format!("NOT_A_FOLDER:{}", dir.display()))?;
    let target = parent.join(name);
    if target == dir {
        return Ok(target);
    }
    if target.exists() && !same_folder(dir, &target) {
        return Err(format!("NAME_TAKEN:{name}"));
    }
    if target.exists() {
        // Only the letter case changes, on a system that ignores it: through a temporary name.
        let temporary = parent.join(format!("{name}.ph-rename-{}", std::process::id()));
        rename_with_retries(dir, &temporary)?;
        if let Err(error) = rename_with_retries(&temporary, &target) {
            let _ = fs::rename(&temporary, dir);
            return Err(error);
        }
    } else {
        rename_with_retries(dir, &target)?;
    }
    Ok(target)
}

/// Whether two paths name the same folder (a change of letter case on a system that ignores it).
#[cfg(unix)]
fn same_folder(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_folder(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

fn rename_with_retries(from: &Path, to: &Path) -> Result<(), String> {
    const TRIES: u32 = 6;
    for attempt in 1..=TRIES {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) if is_busy(&error) && attempt < TRIES => std::thread::sleep(Duration::from_millis(150)),
            Err(error) if is_busy(&error) => return Err(format!("FOLDER_BUSY:{}", from.display())),
            Err(error) => return Err(format!("FILE_ERROR:{error}")),
        }
    }
    unreachable!()
}

/// Windows refuses to rename a folder while a program has it open (a terminal inside it, an open
/// file); other systems allow it.
fn is_busy(error: &io::Error) -> bool {
    // ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION
    cfg!(windows) && matches!(error.raw_os_error(), Some(5) | Some(32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_no_system_accepts_are_refused() {
        assert_eq!(check_folder_name("  site  ").unwrap(), "site");
        assert_eq!(check_folder_name(" ").unwrap_err(), "NAME_EMPTY");
        for name in ["a/b", "a\\b", "a:b", "..", "a?"] {
            assert_eq!(check_folder_name(name).unwrap_err(), "NAME_INVALID_CHARS", "{name}");
        }
    }

    #[test]
    fn a_new_folder_never_takes_over_an_existing_one() {
        let root = tempfile::TempDir::new().unwrap();
        let parent = root.path().join("WorkSpace").join("Projects");
        let created = create_folder(&parent, " site ").unwrap();
        assert_eq!(created, parent.join("site"));
        assert!(created.is_dir());
        assert!(create_folder(&parent, "site").unwrap_err().starts_with("FOLDER_EXISTS"));
        assert_eq!(create_folder(&parent, "a/b").unwrap_err(), "NAME_INVALID_CHARS");

        write_readme(&created, "  A small site.  ").unwrap();
        assert_eq!(fs::read_to_string(created.join("README.md")).unwrap(), "# site\n\nA small site.\n");
    }

    #[test]
    fn a_folder_is_renamed_with_its_contents() {
        let root = tempfile::TempDir::new().unwrap();
        let dir = root.path().join("XX");
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::write(dir.join("a.txt"), "a").unwrap();

        let renamed = rename_folder(&dir, "11").unwrap();
        assert_eq!(renamed, root.path().join("11"));
        assert!(!dir.exists());
        assert_eq!(fs::read_to_string(renamed.join("a.txt")).unwrap(), "a");
        assert!(renamed.join(".git").is_dir());
    }

    #[test]
    fn a_taken_name_is_refused_and_nothing_moves() {
        let root = tempfile::TempDir::new().unwrap();
        let dir = root.path().join("a");
        fs::create_dir(&dir).unwrap();
        fs::create_dir(root.path().join("b")).unwrap();
        assert!(rename_folder(&dir, "b").unwrap_err().starts_with("NAME_TAKEN"));
        assert!(dir.is_dir());
    }

    #[test]
    fn only_the_letter_case_can_change() {
        let root = tempfile::TempDir::new().unwrap();
        let dir = root.path().join("site");
        fs::create_dir(&dir).unwrap();
        let renamed = rename_folder(&dir, "Site").unwrap();
        let names: Vec<String> = fs::read_dir(root.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["Site"]);
        assert!(renamed.is_dir());
    }
}

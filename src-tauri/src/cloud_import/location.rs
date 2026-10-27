//! Where cloud repositories are put on this computer: the folder chosen in the settings, or else
//!
//! - Windows: `WorkSpace\Projects` on the first local disk other than the system one (code is
//!   kept off the system disk), or on the system disk when it is the only one.
//! - macOS and Linux: `WorkSpace/Projects` in the home folder; there is usually one disk.

use crate::settings::AppSettings;
use serde::Serialize;
use std::path::PathBuf;

const WORKSPACE: [&str; 2] = ["WorkSpace", "Projects"];

#[derive(Debug, Clone, Serialize)]
pub struct ImportDirView {
    pub path: String,
    /// No folder was chosen: `path` is the default for this computer.
    pub is_default: bool,
}

pub fn import_dir(settings: &AppSettings) -> ImportDirView {
    match settings.cloud_import_dir.as_deref().map(str::trim).filter(|dir| !dir.is_empty()) {
        Some(dir) => ImportDirView { path: dir.to_string(), is_default: false },
        None => ImportDirView { path: default_dir().to_string_lossy().into_owned(), is_default: true },
    }
}

/// The folder `folder` inside `parent` a repository goes into; `folder` must be one plain name.
pub fn target_folder(parent: &str, folder: &str) -> Result<PathBuf, String> {
    let folder = folder.trim();
    if folder.is_empty() {
        return Err("NAME_EMPTY".to_string());
    }
    // Characters no system accepts in a folder name (Windows is the strictest).
    if folder == "." || folder == ".." || folder.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err("NAME_INVALID_CHARS".to_string());
    }
    Ok(PathBuf::from(parent.trim()).join(folder))
}

fn default_dir() -> PathBuf {
    let mut dir = base_dir();
    dir.extend(WORKSPACE);
    dir
}

#[cfg(windows)]
fn base_dir() -> PathBuf {
    let system = std::env::var("SystemDrive")
        .ok()
        .and_then(|drive| drive.chars().next())
        .unwrap_or('C');
    PathBuf::from(format!("{}:\\", pick_drive(&fixed_drives(), system)))
}

#[cfg(not(windows))]
fn base_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(std::env::temp_dir)
}

/// The letters of the computer's local disks; removable, network and optical drives are left out.
#[cfg(windows)]
fn fixed_drives() -> Vec<char> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const DRIVE_FIXED: u32 = 3;

    // SAFETY: no arguments; returns a bit per drive letter in use.
    let mask = unsafe { GetLogicalDrives() };
    ('A'..='Z')
        .enumerate()
        .filter(|(bit, _)| mask & (1 << bit) != 0)
        .map(|(_, letter)| letter)
        .filter(|letter| {
            let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain([0]).collect();
            // SAFETY: `root` is a valid, nul-terminated wide string that outlives the call.
            unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
        })
        .collect()
}

/// The first local disk after the system one in letter order, else the system disk.
#[cfg_attr(not(windows), allow(dead_code))]
fn pick_drive(fixed: &[char], system: char) -> char {
    let system = system.to_ascii_uppercase();
    fixed
        .iter()
        .map(char::to_ascii_uppercase)
        .find(|letter| *letter != system)
        .unwrap_or(system)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_local_disk_is_preferred_over_the_system_one() {
        assert_eq!(pick_drive(&['C', 'D', 'E'], 'C'), 'D');
        assert_eq!(pick_drive(&['C', 'E'], 'c'), 'E');
        assert_eq!(pick_drive(&['C'], 'C'), 'C');
        assert_eq!(pick_drive(&[], 'C'), 'C');
        // A system disk with another letter is skipped the same way.
        assert_eq!(pick_drive(&['C', 'D'], 'D'), 'C');
    }

    #[test]
    fn the_default_ends_in_workspace_projects() {
        let dir = default_dir();
        assert!(dir.ends_with(PathBuf::from("WorkSpace").join("Projects")), "{dir:?}");
        assert!(dir.is_absolute(), "{dir:?}");
    }

    #[test]
    fn a_chosen_folder_wins_over_the_default() {
        let mut settings = AppSettings::default();
        assert!(import_dir(&settings).is_default);
        settings.cloud_import_dir = Some("  ".to_string());
        assert!(import_dir(&settings).is_default);
        settings.cloud_import_dir = Some("/data/code".to_string());
        let dir = import_dir(&settings);
        assert_eq!((dir.path.as_str(), dir.is_default), ("/data/code", false));
    }

    #[test]
    fn folder_names_must_be_one_plain_name() {
        assert_eq!(target_folder("/code", " site ").unwrap(), PathBuf::from("/code").join("site"));
        assert_eq!(target_folder("/code", "  ").unwrap_err(), "NAME_EMPTY");
        for bad in ["a/b", "a\\b", "..", "c:x"] {
            assert_eq!(target_folder("/code", bad).unwrap_err(), "NAME_INVALID_CHARS", "{bad}");
        }
    }
}

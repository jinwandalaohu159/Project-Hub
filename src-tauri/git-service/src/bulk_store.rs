//! Staging, fast also for thousands of files.
//!
//! `git add` stores every new file as a file of its own inside `.git`, one after another. Creating a
//! file takes milliseconds on Windows, so the first save of a big project took minutes. When many
//! files are new or changed, their contents therefore go into a single pack first (`git
//! fast-import`), read by several threads; `git add` then finds them stored and only lists them.
//!
//! `git add` stays in charge of what is recorded. The pack is a head start: a file that changed
//! meanwhile, could not be read or is stored differently than guessed is simply stored by git.

use crate::GitService;
use std::collections::HashSet;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

/// Below this git alone is quick enough.
const MIN_FILES: usize = 200;
/// Larger files are left to git: they are few, and must not pile up in memory.
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_READERS: usize = 8;

impl GitService {
    /// `git add --all`: everything, or only what `pathspecs` name literally. `envs` may name
    /// another index than the repository's own.
    pub(crate) fn stage(&self, repo_path: &str, envs: &[(&str, &str)], pathspecs: Option<&[String]>) -> Result<(), String> {
        self.store_many(repo_path, envs, pathspecs);
        match pathspecs {
            None => self.run_git_with_env(repo_path, &["add", "--all"], envs).map(drop),
            Some(specs) => self.with_pathspecs(repo_path, &["add", "--all"], specs),
        }
    }

    /// Stores the contents of new and changed files in one pack when there are many. Best effort.
    fn store_many(&self, repo_path: &str, envs: &[(&str, &str)], pathspecs: Option<&[String]>) {
        if pathspecs.is_some_and(<[String]>::is_empty) {
            return;
        }
        let list = ["ls-files", "-z", "--others", "--modified", "--exclude-standard"];
        let Ok(listed) = self.run_git_with_env(repo_path, &list, envs) else {
            return;
        };
        let wanted: Option<HashSet<&str>> =
            pathspecs.map(|specs| specs.iter().map(|spec| spec.trim_end_matches('/')).collect());
        let files: Vec<PathBuf> = listed
            .split('\0')
            // A nested repository is listed as "folder/".
            .filter(|path| !path.is_empty() && !path.ends_with('/'))
            .filter(|path| wanted.as_ref().is_none_or(|wanted| is_within(path, wanted)))
            .map(|path| Path::new(repo_path).join(path))
            .collect();
        if files.len() >= MIN_FILES {
            let _ = self.pack_files(repo_path, &files);
        }
    }

    fn pack_files(&self, repo_path: &str, files: &[PathBuf]) -> std::io::Result<()> {
        let text_with_lf = self.stores_text_with_lf(repo_path);
        let mut child = self
            // Always keep the pack, however small, instead of unpacking it into single files.
            .base_command(repo_path, &["-c", "fastimport.unpackLimit=0", "fast-import", "--quiet"], &[])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let Some(stdin) = child.stdin.take() else {
            return Ok(());
        };
        let readers = std::thread::available_parallelism().map_or(1, usize::from).min(MAX_READERS);
        let next = AtomicUsize::new(0);
        let written = std::thread::scope(|scope| {
            // Bounded: readers wait for git instead of filling the memory.
            let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(readers * 2);
            for _ in 0..readers {
                let (tx, next) = (tx.clone(), &next);
                scope.spawn(move || {
                    while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let Some(content) = read_small_file(file) else {
                            continue;
                        };
                        let content = if text_with_lf { with_lf(content) } else { content };
                        // Fails once git is gone; there is nobody left to read for.
                        if tx.send(content).is_err() {
                            return;
                        }
                    }
                });
            }
            drop(tx);
            let mut out = BufWriter::with_capacity(1 << 16, stdin);
            rx.into_iter().try_for_each(|content| {
                write!(out, "blob\ndata {}\n", content.len())?;
                out.write_all(&content)?;
                out.write_all(b"\n")
            })?;
            out.flush()
        });
        child.wait()?;
        written
    }

    /// Whether git records text files here with LF line ends whatever they have on disk.
    fn stores_text_with_lf(&self, repo_path: &str) -> bool {
        let autocrlf = self.run_git(repo_path, &["config", "--get", "core.autocrlf"]).unwrap_or_default();
        matches!(autocrlf.trim().to_ascii_lowercase().as_str(), "true" | "input" | "yes" | "on" | "1")
            || fs::read_to_string(Path::new(repo_path).join(".gitattributes")).is_ok_and(|rules| rules.contains("text"))
    }
}

/// Whether `path` is one of `wanted` or lies in a folder that is.
fn is_within(path: &str, wanted: &HashSet<&str>) -> bool {
    wanted.contains(path) || path.match_indices('/').any(|(end, _)| wanted.contains(&path[..end]))
}

fn read_small_file(path: &Path) -> Option<Vec<u8>> {
    // Links are recorded as links, not as what they point at.
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    fs::read(path).ok()
}

/// `content` with CRLF turned into LF, unless git would take it for binary (a NUL byte or a lone CR).
fn with_lf(content: Vec<u8>) -> Vec<u8> {
    let mut has_crlf = false;
    for (i, byte) in content.iter().enumerate() {
        match byte {
            0 => return content,
            b'\r' if content.get(i + 1) == Some(&b'\n') => has_crlf = true,
            b'\r' => return content,
            _ => {}
        }
    }
    if !has_crlf {
        return content;
    }
    // Every CR left belongs to a CRLF.
    content.into_iter().filter(|byte| *byte != b'\r').collect()
}

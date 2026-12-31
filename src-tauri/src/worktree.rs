//! Tells the window when the open project changes on disk: its files, or its versions and records
//! (kept in `.git`). So everything on screen follows what other programs, agents and terminals do.
//!
//! The operating system reports every write; most come from places the window never shows as
//! changes (git's bookkeeping, and what the default rules hide: dependencies, caches, logs). Those
//! are dropped here, and a burst of writes (a save, a checkout, an install) reaches the window once.

use notify::event::{AccessKind, EventKind, MetadataKind, ModifyKind};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::Emitter;

/// Sent with a [`WorktreeChange`].
pub(crate) const WORKTREE_CHANGED_EVENT: &str = "worktree-changed";

/// What the window hears about one burst of writes.
#[derive(Clone, serde::Serialize)]
struct WorktreeChange {
    /// The watched folder.
    path: String,
    /// Files changed, or which of them count as unsaved.
    files: bool,
    /// Versions or records may have changed.
    records: bool,
}

/// Which parts of the project a write touched.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Touched {
    files: bool,
    records: bool,
}

impl Touched {
    const FILES: Self = Self { files: true, records: false };
    const RECORDS: Self = Self { files: false, records: true };
    const ALL: Self = Self { files: true, records: true };

    fn and(self, other: Self) -> Self {
        Self { files: self.files || other.files, records: self.records || other.records }
    }
}

/// What the current burst has touched so far, collected by the watcher and taken when it is over.
#[derive(Default)]
struct Pending {
    files: AtomicBool,
    records: AtomicBool,
}

impl Pending {
    fn add(&self, touched: Touched) {
        if touched.files {
            self.files.store(true, Ordering::SeqCst);
        }
        if touched.records {
            self.records.store(true, Ordering::SeqCst);
        }
    }

    fn take(&self) -> Touched {
        Touched { files: self.files.swap(false, Ordering::SeqCst), records: self.records.swap(false, Ordering::SeqCst) }
    }
}

/// A burst counts as over after this long without writes…
const QUIET: Duration = Duration::from_millis(300);
/// …or after this long in any case, so a long install still shows progress.
const MAX_WAIT: Duration = Duration::from_secs(2);

/// Watches one project folder until dropped.
pub struct WorktreeWatch {
    root: PathBuf,
    _watcher: RecommendedWatcher,
}

impl WorktreeWatch {
    pub(crate) fn start(app: tauri::AppHandle, root: &str) -> Result<Self, String> {
        let root_path = PathBuf::from(root);
        // Events may name the folder by its real path (macOS resolves links); either way it is ours.
        let roots = [root_path.clone(), std::fs::canonicalize(&root_path).unwrap_or_else(|_| root_path.clone())];
        // Holds at most one pending signal: further writes in a burst only need to keep it there.
        let (tx, rx) = mpsc::sync_channel::<()>(1);
        let pending = Arc::new(Pending::default());
        let collected = pending.clone();
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            // An error means reports were lost: anything may have changed.
            let touched = event.map_or(Touched::ALL, |event| touched_by(&event, &roots));
            if touched != Touched::default() {
                collected.add(touched);
                // Full means a signal is already waiting, which covers this write too.
                let _ = tx.try_send(());
            }
        })
        .map_err(|error| error.to_string())?;
        watcher.watch(&root_path, RecursiveMode::Recursive).map_err(|error| error.to_string())?;

        let path = root.to_string();
        // Ends when the watcher is dropped, which drops the sending side.
        std::thread::spawn(move || {
            forward_bursts(&rx, QUIET, MAX_WAIT, || {
                let Touched { files, records } = pending.take();
                // A signal sent just as the burst before was taken has nothing left to say.
                if files || records {
                    let _ = app.emit(WORKTREE_CHANGED_EVENT, WorktreeChange { path: path.clone(), files, records });
                }
            })
        });

        Ok(Self { root: root_path, _watcher: watcher })
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}

/// What `event` changed of what the window shows. Reads (and the access times they touch) change
/// nothing; on some systems the window's own reads would otherwise report back to it.
fn touched_by(event: &notify::Event, roots: &[PathBuf]) -> Touched {
    if event.need_rescan() {
        return Touched::ALL;
    }
    let is_read = matches!(event.kind, EventKind::Access(AccessKind::Read | AccessKind::Open(_) | AccessKind::Any))
        || matches!(event.kind, EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime)));
    if is_read {
        return Touched::default();
    }
    event.paths.iter().map(|path| touched_at(roots, path)).fold(Touched::default(), Touched::and)
}

/// What a write to `path` changes; nothing for paths outside the project, hidden by the default
/// rules, or in git's bookkeeping.
fn touched_at(roots: &[PathBuf], path: &Path) -> Touched {
    let Some(relative) = roots.iter().find_map(|root| path.strip_prefix(root).ok()) else {
        return Touched::default();
    };
    match relative.strip_prefix(".git") {
        Ok(inside) => touched_in_git(inside),
        Err(_) if git_service::hidden_by_default(relative) => Touched::default(),
        Err(_) => Touched::FILES,
    }
}

/// `inside` is relative to `.git`. Versions, records and the current version are HEAD and the refs
/// (single files, packed, or a reftable); the index and the exclude rules decide what is unsaved.
fn touched_in_git(inside: &Path) -> Touched {
    // Git writes "<file>.lock" first and renames it; the rename reports the file itself.
    if inside.extension().is_some_and(|extension| extension == "lock") {
        return Touched::default();
    }
    let mut parts = inside.iter().filter_map(|part| part.to_str());
    match (parts.next(), parts.next()) {
        (Some("HEAD" | "packed-refs"), None) | (Some("refs" | "reftable"), _) => Touched::RECORDS,
        (Some("index"), None) | (Some("info"), Some("exclude")) => Touched::FILES,
        _ => Touched::default(),
    }
}

/// Calls `notify` once per burst of signals on `rx`: when `quiet` passes without one, or `max_wait`
/// after the burst began. Returns when the sending side is gone (the watch ended), without
/// reporting a burst it cut short.
fn forward_bursts(rx: &Receiver<()>, quiet: Duration, max_wait: Duration, notify: impl Fn()) {
    while rx.recv().is_ok() {
        let started = Instant::now();
        loop {
            let left = max_wait.saturating_sub(started.elapsed());
            if left.is_zero() {
                break;
            }
            match rx.recv_timeout(quiet.min(left)) {
                Ok(()) => continue,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// Guards against versions changed in a terminal not showing up, and against git's bookkeeping
    /// (written by the app's own reads and saves) keeping the window busy.
    #[test]
    fn writes_are_told_apart_by_what_they_change() {
        let roots = [PathBuf::from("/p")];
        let touched = |path: &str| touched_at(&roots, Path::new(path));
        for path in ["/p/.git/HEAD", "/p/.git/packed-refs", "/p/.git/refs/heads/feature/x", "/p/.git/refs/project-hub/drafts/main"] {
            assert_eq!(touched(path), Touched::RECORDS, "{path}");
        }
        for path in ["/p/src/main.rs", "/p/.gitignore", "/p/.git/index", "/p/.git/info/exclude"] {
            assert_eq!(touched(path), Touched::FILES, "{path}");
        }
        for path in [
            "/p/.git",
            "/p/.git/index.lock",
            "/p/.git/refs/heads/main.lock",
            "/p/.git/objects/ab/cdef",
            "/p/.git/logs/HEAD",
            "/p/.git/FETCH_HEAD",
            "/p/.git/project-hub/logs/project-hub.log",
            "/p/node_modules/vue/index.js",
            "/elsewhere/a.txt",
        ] {
            assert_eq!(touched(path), Touched::default(), "{path}");
        }
    }

    #[test]
    fn a_burst_is_reported_once() {
        let (tx, rx) = mpsc::sync_channel::<()>(1);
        let sender = std::thread::spawn(move || {
            for _ in 0..5 {
                let _ = tx.try_send(());
                std::thread::sleep(Duration::from_millis(5));
            }
            // Still watching while the burst settles.
            std::thread::sleep(Duration::from_millis(300));
        });
        let calls = Cell::new(0);
        forward_bursts(&rx, Duration::from_millis(100), Duration::from_secs(5), || calls.set(calls.get() + 1));
        sender.join().unwrap();
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_long_burst_is_still_reported_along_the_way() {
        let (tx, rx) = mpsc::sync_channel::<()>(1);
        let sender = std::thread::spawn(move || {
            let started = Instant::now();
            while started.elapsed() < Duration::from_millis(250) {
                let _ = tx.try_send(());
                std::thread::sleep(Duration::from_millis(5));
            }
            std::thread::sleep(Duration::from_millis(300));
        });
        let calls = Cell::new(0);
        forward_bursts(&rx, Duration::from_millis(100), Duration::from_millis(60), || calls.set(calls.get() + 1));
        sender.join().unwrap();
        assert!(calls.get() >= 2, "{}", calls.get());
    }
}

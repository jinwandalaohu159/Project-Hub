//! Keeping status checks fast after files were touched without changing.
//!
//! Git compares a file by its size and times and only reads it when those differ from what its index
//! remembers. After a project was copied or rewritten by another tool they differ for every file, and
//! since checks normally do not write the index (see `command.rs`), every single check would read the
//! whole project again. So once a check was slow, the next one may write down what it finds.

use crate::housekeeping::repo_key;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const SLOW_CHECK: Duration = Duration::from_secs(1);
/// A project that stays slow has another reason; it is not tried again before this.
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
struct Checks {
    due: bool,
    refreshed: Option<Instant>,
}

fn all_checks() -> MutexGuard<'static, HashMap<String, Checks>> {
    static CHECKS: OnceLock<Mutex<HashMap<String, Checks>>> = OnceLock::new();
    CHECKS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Whether the check about to run should refresh the index; true once per slow spell.
pub(crate) fn take_refresh_due(repo_path: &str) -> bool {
    let mut checks = all_checks();
    let Some(checks) = checks.get_mut(&repo_key(repo_path)).filter(|checks| checks.due) else {
        return false;
    };
    checks.due = false;
    checks.refreshed = Some(Instant::now());
    true
}

/// Remembers how long a check took.
pub(crate) fn note_check(repo_path: &str, took: Duration) {
    if took < SLOW_CHECK {
        return;
    }
    let mut checks = all_checks();
    let checks = checks.entry(repo_key(repo_path)).or_default();
    checks.due = checks.refreshed.is_none_or(|at| at.elapsed() >= RETRY_AFTER);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards against re-reading a whole copied project on every check, and against locking the
    /// index on every check of a project that is slow for another reason.
    #[test]
    fn a_slow_check_earns_one_refresh() {
        let repo = "/stat-cache/a";
        note_check(repo, Duration::from_millis(200));
        assert!(!take_refresh_due(repo));
        note_check(repo, Duration::from_secs(3));
        assert!(take_refresh_due(repo));
        assert!(!take_refresh_due(repo));
        note_check(repo, Duration::from_secs(3));
        assert!(!take_refresh_due(repo));
    }
}

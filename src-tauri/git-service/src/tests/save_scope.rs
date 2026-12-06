//! Saving some of the unsaved changes: only the picked ones, or all but the left-out ones.

use super::*;

fn scope_repo() -> TestRepo {
    let repo = TestRepo::new();
    repo.modify_file("a.txt", "a1");
    repo.modify_file("b.txt", "b1");
    repo.modify_file("gone.txt", "g1");
    svc().save_version(&repo.path, "base").unwrap();
    repo
}

fn unsaved(repo: &TestRepo) -> Vec<String> {
    let mut paths: Vec<String> = svc().get_status(&repo.path).unwrap().into_iter().map(|diff| diff.path).collect();
    paths.sort();
    paths
}

fn recorded_files(repo: &TestRepo) -> Vec<String> {
    let mut files: Vec<String> = git_out(&repo.path, &["diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"])
        .lines()
        .map(str::to_string)
        .collect();
    files.sort();
    files
}

/// Guards: a partial save recording everything, or losing the changes it leaves out.
#[test]
fn only_records_the_picked_changes_and_leaves_the_rest_unsaved() {
    let repo = scope_repo();
    repo.modify_file("a.txt", "a2");
    repo.modify_file("b.txt", "b2");
    fs::remove_file(Path::new(&repo.path).join("gone.txt")).unwrap();
    fs::create_dir_all(Path::new(&repo.path).join("new/deep")).unwrap();
    repo.modify_file("new/deep/n.txt", "n");

    let scope = SaveScope::Only(vec!["a.txt".into(), "gone.txt".into(), "new/".into()]);
    let outcome = svc().save_changes(&repo.path, "partial", &scope).unwrap();

    assert_eq!(outcome, SaveOutcome { recorded: true, unmatched: vec![] });
    assert_eq!(recorded_files(&repo), ["a.txt", "gone.txt", "new/deep/n.txt"]);
    assert_eq!(unsaved(&repo), ["b.txt"]);
    assert_eq!(read(&repo, "b.txt").as_deref(), Some("b2"));
}

/// Guards: left-out changes being recorded (or dropped from disk), new files included.
#[test]
fn except_records_everything_but_the_left_out_changes() {
    let repo = scope_repo();
    repo.modify_file("a.txt", "a2");
    repo.modify_file("b.txt", "b2");
    repo.modify_file("draft.txt", "keep me out");
    fs::remove_file(Path::new(&repo.path).join("gone.txt")).unwrap();

    let scope = SaveScope::Except(vec!["b.txt".into(), "draft.txt".into()]);
    let outcome = svc().save_changes(&repo.path, "all but two", &scope).unwrap();

    assert!(outcome.recorded);
    assert_eq!(recorded_files(&repo), ["a.txt", "gone.txt"]);
    assert_eq!(unsaved(&repo), ["b.txt", "draft.txt"]);
    assert_eq!(read(&repo, "draft.txt").as_deref(), Some("keep me out"));
}

/// Guards: a mistyped or already-saved path making an empty record, or saving everything instead.
#[test]
fn picking_nothing_that_changed_records_nothing_and_names_the_paths() {
    let repo = scope_repo();
    repo.modify_file("a.txt", "a2");
    let head = git_out(&repo.path, &["rev-parse", "HEAD"]);

    let outcome = svc()
        .save_changes(&repo.path, "nothing", &SaveScope::Only(vec!["b.txt".into(), "nope.txt".into()]))
        .unwrap();

    assert_eq!(outcome, SaveOutcome { recorded: false, unmatched: vec!["b.txt".into(), "nope.txt".into()] });
    assert_eq!(git_out(&repo.path, &["rev-parse", "HEAD"]), head);
    assert_eq!(unsaved(&repo), ["a.txt"]);
}

/// Guards: an agent naming a folder (not itself a listed change) saving nothing.
#[test]
fn a_folder_path_picks_the_changes_inside_it() {
    let repo = scope_repo();
    fs::create_dir_all(Path::new(&repo.path).join("src")).unwrap();
    repo.modify_file("src/one.txt", "1");
    repo.modify_file("src/two.txt", "2");
    svc().save_version(&repo.path, "src").unwrap();
    repo.modify_file("src/one.txt", "1b");
    repo.modify_file("src/two.txt", "2b");
    repo.modify_file("a.txt", "a2");

    let outcome = svc().save_changes(&repo.path, "src only", &SaveScope::Only(vec!["./src/".into()])).unwrap();

    assert!(outcome.recorded && outcome.unmatched.is_empty());
    assert_eq!(recorded_files(&repo), ["src/one.txt", "src/two.txt"]);
    assert_eq!(unsaved(&repo), ["a.txt"]);
}

/// Guards: glob characters in a file name picking other files too.
#[test]
fn paths_are_taken_literally() {
    let repo = scope_repo();
    repo.modify_file("[ab].txt", "literal");

    let outcome = svc().save_changes(&repo.path, "brackets", &SaveScope::Only(vec!["[ab].txt".into()])).unwrap();

    assert!(outcome.recorded);
    assert_eq!(recorded_files(&repo), ["[ab].txt"]);
    assert!(unsaved(&repo).is_empty());
    repo.modify_file("a.txt", "a2");
    repo.modify_file("b.txt", "b2");
    svc().save_changes(&repo.path, "not them", &SaveScope::Except(vec!["[ab].txt".into()])).unwrap();
    assert_eq!(recorded_files(&repo), ["a.txt", "b.txt"]);
}

/// Guards: a saved file in a once-empty folder leaving the folder's stale marker as a change forever.
#[test]
fn a_folders_marker_follows_the_files_picked_inside_it() {
    let repo = scope_repo();
    fs::create_dir_all(Path::new(&repo.path).join("box")).unwrap();
    svc().save_version(&repo.path, "empty box").unwrap();
    repo.modify_file("box/item.txt", "item");
    repo.modify_file("a.txt", "a2");

    let outcome = svc().save_changes(&repo.path, "fill box", &SaveScope::Only(vec!["box/item.txt".into()])).unwrap();

    assert!(outcome.recorded);
    assert_eq!(recorded_files(&repo), ["box/.project-hub-keep", "box/item.txt"]);
    assert_eq!(unsaved(&repo), ["a.txt"]);
}

/// Guards: saving part of a conflicted merge either dropping the merge (the index reset clears
/// MERGE_HEAD) or recording it as done with the left-out files taken from this side only.
#[test]
fn a_merge_waiting_to_be_saved_is_only_saved_whole() {
    let repo = scope_repo();
    let main = git_out(&repo.path, &["branch", "--show-current"]);
    git_out(&repo.path, &["checkout", "-b", "other"]);
    repo.modify_file("a.txt", "theirs");
    svc().save_version(&repo.path, "theirs").unwrap();
    git_out(&repo.path, &["checkout", &main]);
    repo.modify_file("a.txt", "ours");
    svc().save_version(&repo.path, "ours").unwrap();
    assert!(svc().merge_branch(&repo.path, "other").is_err());
    repo.modify_file("a.txt", "resolved");
    repo.modify_file("b.txt", "b2");

    for scope in [SaveScope::Only(vec!["b.txt".into()]), SaveScope::Except(vec!["a.txt".into()])] {
        let error = svc().save_changes(&repo.path, "part", &scope).unwrap_err();
        assert_eq!(error, SAVE_PARTIAL_DURING_MERGE);
    }
    assert!(!git_out(&repo.path, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_empty());

    svc().save_version(&repo.path, "merged").unwrap();
    assert_eq!(git_out(&repo.path, &["rev-list", "--parents", "-n1", "HEAD"]).split(' ').count(), 3);
}

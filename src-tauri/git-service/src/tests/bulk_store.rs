//! Saving, switching and bringing back projects with many files.

use super::*;

/// Enough files for the packed way of storing them.
const MANY: usize = 260;

fn write_many(repo: &TestRepo, folder: &str) {
    fs::create_dir_all(Path::new(&repo.path).join(folder)).unwrap();
    for i in 0..MANY {
        repo.modify_file(&format!("{folder}/f{i}.txt"), &format!("line {i}\r\nsecond\r\n"));
    }
}

fn single_objects(repo: &TestRepo) -> usize {
    let count = git_out(&repo.path, &["count-objects"]);
    count.split_whitespace().next().unwrap().parse().unwrap()
}

/// Guards against the first save of a big project storing every file on its own again (minutes on
/// Windows), and against the fast way recording anything else than plain `git add` would.
#[test]
fn many_new_files_are_stored_together_and_recorded_like_git_does() {
    let repo = TestRepo::new();
    git_out(&repo.path, &["config", "core.autocrlf", "true"]);
    write_many(&repo, "src");
    fs::write(Path::new(&repo.path).join("src/photo.bin"), b"\x00\r\n\x01\r\n").unwrap();
    repo.modify_file("src/lone-cr.txt", "a\rb\r\n");

    // What git itself makes of the same files, in an index of its own.
    let index = Path::new(&repo.path).join(".git/expected.index");
    let expected = |args: &[&str]| {
        let output = Command::new("git").args(args).current_dir(&repo.path).env("GIT_INDEX_FILE", &index).output().unwrap();
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    };
    let before = single_objects(&repo);
    svc().save_version(&repo.path, "many").unwrap();
    let stored_alone = single_objects(&repo) - before;
    expected(&["add", "--all"]);

    assert_eq!(git_out(&repo.path, &["rev-parse", "HEAD^{tree}"]), expected(&["write-tree"]));
    assert!(stored_alone < 20, "{stored_alone} files were stored on their own");
    assert!(!svc().has_unsaved_changes(&repo.path).unwrap());
}

/// Guards against files missing or left over when many are written by several workers at once: in a
/// switch between versions, and when unsaved work is put aside and brought back.
#[test]
fn many_files_survive_switching_and_putting_aside() {
    let repo = TestRepo::new();
    let main = git_out(&repo.path, &["branch", "--show-current"]);
    repo.create_branch("other");
    write_many(&repo, "src/deep");
    svc().save_version(&repo.path, "many").unwrap();
    svc().switch_branch(&repo.path, "other").unwrap();
    assert!(!Path::new(&repo.path).join("src").exists());
    svc().switch_branch(&repo.path, &main).unwrap();
    assert_eq!(fs::read_dir(Path::new(&repo.path).join("src/deep")).unwrap().count(), MANY);

    write_many(&repo, "draft");
    fs::remove_file(Path::new(&repo.path).join("src/deep/f0.txt")).unwrap();
    let before = svc().get_status(&repo.path).unwrap().len();
    assert!(svc().stash_to_draft(&repo.path).unwrap());
    assert!(!Path::new(&repo.path).join("draft").exists());
    svc().restore_draft(&repo.path).unwrap();
    assert_eq!(fs::read_dir(Path::new(&repo.path).join("draft")).unwrap().count(), MANY);
    assert!(!Path::new(&repo.path).join("src/deep/f0.txt").exists());
    assert_eq!(svc().get_status(&repo.path).unwrap().len(), before);
    assert_eq!(read(&repo, "draft/f7.txt").unwrap(), "line 7\r\nsecond\r\n");
}

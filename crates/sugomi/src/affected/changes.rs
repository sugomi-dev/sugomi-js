//! The files a branch changes, as git knows them.

use std::collections::BTreeSet;
use std::path::Path;

/// The files changed since the branch left `reference` (from their merge base): committed,
/// staged, unstaged and untracked, relative to `root`. Git's message when it cannot tell.
pub fn since(root: &Path, reference: &str) -> Result<BTreeSet<String>, String> {
    // `-z` keeps each name as it is, where git would quote one with spaces or accents.
    let mut files = run(
        "git",
        root,
        &[
            "diff",
            "--name-only",
            "--relative",
            "-z",
            "--merge-base",
            reference,
        ],
    )?;
    files.extend(run(
        "git",
        root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?);
    Ok(files)
}

/// The names `program` (git) prints, each ended by a NUL, or its message when it fails.
fn run(program: &str, root: &Path, args: &[&str]) -> Result<BTreeSet<String>, String> {
    let output = std::process::Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Runs git in `root`, and panics when it fails.
    pub(crate) fn git(root: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?}: {status:?}");
    }

    /// A repository with `files` committed on `main`.
    pub(crate) fn repository(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, files);
        git(root, &["init", "-q", "-b", "main"]);
        git(root, &["config", "user.email", "test@example.com"]);
        git(root, &["config", "user.name", "test"]);
        git(root, &["config", "commit.gpgsign", "false"]);
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", "initial"]);
        dir
    }

    pub(crate) fn write(root: &Path, files: &[(&str, &str)]) {
        for (path, content) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
    }

    fn set(files: &[&str]) -> BTreeSet<String> {
        files.iter().map(|file| file.to_string()).collect()
    }

    #[test]
    fn the_changes_of_a_branch_are_committed_staged_unstaged_and_untracked() {
        let dir = repository(&[
            ("src/a.js", "1"),
            ("src/b.js", "1"),
            ("src/c.js", "1"),
            ("src/d.js", "1"),
            ("src/gone.js", "1"),
            ("src/same.js", "1"),
        ]);
        let root = dir.path();
        git(root, &["checkout", "-q", "-b", "feature"]);
        write(root, &[("src/a.js", "2")]);
        git(root, &["commit", "-q", "-am", "committed"]);
        // `main` moves on after the branch left it: its own changes are not the branch's.
        git(root, &["checkout", "-q", "main"]);
        write(root, &[("src/same.js", "main")]);
        git(root, &["commit", "-q", "-am", "on main"]);
        git(root, &["checkout", "-q", "feature"]);
        write(
            root,
            &[
                ("src/b.js", "2"),
                ("src/c.js", "2"),
                ("src/new file.js", "1"),
            ],
        );
        git(root, &["add", "src/b.js"]);
        std::fs::remove_file(root.join("src/gone.js")).unwrap();
        assert_eq!(
            since(root, "main"),
            Ok(set(&[
                "src/a.js",
                "src/b.js",
                "src/c.js",
                "src/gone.js",
                "src/new file.js"
            ]))
        );
    }

    #[test]
    fn the_changes_are_relative_to_the_folder_it_runs_in() {
        let dir = repository(&[("apps/api/a.js", "1"), ("packages/b.js", "1")]);
        let root = dir.path();
        write(
            root,
            &[
                ("apps/api/a.js", "2"),
                ("packages/b.js", "2"),
                ("apps/api/n.js", ""),
            ],
        );
        assert_eq!(
            since(&root.join("apps/api"), "HEAD"),
            Ok(set(&["a.js", "n.js"]))
        );
    }

    #[test]
    fn a_reference_git_does_not_know_is_an_error() {
        let dir = repository(&[("a.js", "1")]);
        let error = since(dir.path(), "nope").unwrap_err();
        assert!(error.contains("nope"), "{error}");
    }

    #[test]
    fn without_git_it_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let error = run("git-that-is-not-installed", dir.path(), &["status"]).unwrap_err();
        assert!(
            error.starts_with("cannot run git-that-is-not-installed: "),
            "{error}"
        );
    }

    #[test]
    fn outside_a_repository_it_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(since(dir.path(), "main").is_err());
    }
}

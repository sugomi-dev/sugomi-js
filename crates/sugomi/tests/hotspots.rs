//! `sugomi hotspots`: the files that change most and are the most complex.

use std::path::Path;

use serde_json::{Value, json};

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

fn git(root: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = std::iter::once("hotspots")
        .chain(args.iter().copied())
        .map(String::from)
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::cli::run(&args, root, false, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// src/a.js changes three times and branches twice; src/b.js changes twice and never branches;
/// lib/c.js changes once and branches once. A file that is no source, one that is gone and one
/// that does not parse are no hotspots.
pub fn repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        &[
            ("src/a.js", "if (x) {}\n"),
            ("src/b.js", "module.exports = 1;\n"),
            ("lib/c.js", "module.exports = x ? 1 : 2;\n"),
            ("src/broken.js", "if (\n"),
            ("gone.js", "1;\n"),
            ("README.md", "# a\n"),
        ],
    );
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "test@example.com"]);
    git(root, &["config", "user.name", "test"]);
    git(root, &["config", "commit.gpgsign", "false"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "initial"]);
    write(
        root,
        &[
            ("src/a.js", "if (x) {}\nif (y) {}\n"),
            ("README.md", "# b\n"),
        ],
    );
    std::fs::remove_file(root.join("gone.js")).unwrap();
    git(root, &["commit", "-q", "-am", "two"]);
    write(
        root,
        &[
            ("src/a.js", "if (x) {}\nif (y) {}\n// three\n"),
            ("src/b.js", "module.exports = 2;\n"),
        ],
    );
    git(root, &["commit", "-q", "-am", "three"]);
    dir
}

#[test]
fn hotspots_rank_the_files_by_their_commits_times_their_complexity() {
    let dir = repository();
    let root = dir.path();
    let (code, out, err) = run(root, &[]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "file      commits  complexity  score\n\
         src/a.js        3           3      9\n\
         lib/c.js        1           2      2\n\
         src/b.js        2           1      2\n"
    );
    let (_, out, _) = run(root, &["src", "--top", "1"]);
    assert_eq!(
        out,
        "file      commits  complexity  score\nsrc/a.js        3           3      9\n"
    );
    let (_, out, _) = run(root, &["lib/", "--json", "--since", "1 year ago"]);
    let out: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        out,
        json!({"hotspots": [{"file": "lib/c.js", "commits": 1, "complexity": 2, "score": 2}]})
    );
    let (code, out, _) = run(root, &["--since", "2099-01-01"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "No file under . changed since 2099-01-01.\n")
    );
}

#[test]
fn hotspots_say_how_to_call_them_and_need_git() {
    let dir = repository();
    let (code, out, _) = run(dir.path(), &["--help"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("commits") && out.contains("usage: sugomi hotspots"),
        "{out}"
    );
    for args in [
        &["--top", "x"][..],
        &["--top", "0"],
        &["--since"],
        &["--nope"],
        &["a", "b"],
    ] {
        let (code, _, err) = run(dir.path(), args);
        assert_eq!(code, 2, "{args:?}");
        assert!(!err.is_empty(), "{args:?}");
    }
    let bare = tempfile::tempdir().unwrap();
    let (code, _, err) = run(bare.path(), &[]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: "), "{err}");
}

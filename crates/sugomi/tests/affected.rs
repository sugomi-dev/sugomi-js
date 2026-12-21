//! `sugomi affected` run against small projects.

use std::path::Path;
use std::process::Command;

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), files);
    dir
}

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

/// The exit code, standard output and standard error of `sugomi affected <args>` in `root`.
fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = std::iter::once("affected")
        .chain(args.iter().copied())
        .map(str::to_string)
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::cli::run(&args, root, false, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// An API in CommonJS: routes over models over a database, each with its test.
const API: &[(&str, &str)] = &[
    (
        "src/index.js",
        "require('./routes/users')(app);\nrequire('./routes/health')(app);",
    ),
    (
        "src/routes/users.js",
        "const { User } = require('../models');",
    ),
    ("src/routes/health.js", "module.exports = () => {};"),
    (
        "src/models.js",
        "exports.User = require('./db').model('user');",
    ),
    ("src/db.js", "module.exports = {};"),
    (
        "test/users.test.js",
        "const users = require('../src/routes/users');",
    ),
    ("test/health.test.js", "require('../src/routes/health');"),
    ("README.md", "# api"),
];

#[test]
fn it_lists_the_changed_files_and_every_file_that_imports_them() {
    let dir = project(API);
    let (code, out, err) = run(dir.path(), &["src/db.js"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "src/db.js\nsrc/index.js\nsrc/models.js\nsrc/routes/users.js\ntest/users.test.js\n"
    );
}

#[test]
fn with_tests_it_lists_only_the_tests_to_run() {
    let dir = project(API);
    let (code, out, _) = run(
        dir.path(),
        &["--tests", "src/models.js", "src/routes/health.js"],
    );
    assert_eq!(code, 0);
    assert_eq!(out, "test/health.test.js\ntest/users.test.js\n");
}

#[test]
fn files_are_named_as_a_shell_completes_them() {
    let dir = project(API);
    let (_, slash, _) = run(dir.path(), &["--tests", "./src/db.js"]);
    let (_, backslash, _) = run(dir.path(), &["--tests", r"src\db.js"]);
    assert_eq!(slash, "test/users.test.js\n");
    assert_eq!(backslash, slash);
}

#[test]
fn a_changed_file_that_is_no_source_is_reported_and_followed_no_further() {
    let dir = project(API);
    let (code, out, err) = run(dir.path(), &["README.md", "src/routes/health.js"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "src/index.js\nsrc/routes/health.js\ntest/health.test.js\n"
    );
    assert_eq!(
        err,
        "sugomi affected: README.md is no JavaScript or TypeScript source: what depends on it is not followed\n"
    );
}

#[test]
fn json_has_the_changes_split_by_whether_they_are_sources_and_what_they_affect() {
    let dir = project(API);
    let (code, out, err) = run(dir.path(), &["--json", "--tests", "src/db.js", "README.md"]);
    assert_eq!((code, err.as_str()), (0, ""));
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "changed": ["src/db.js"],
            "unknown": ["README.md"],
            "affected": ["test/users.test.js"],
        })
    );
}

#[test]
fn since_takes_the_changes_of_the_branch_from_git() {
    let dir = project(API);
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "test@example.com"]);
    git(root, &["config", "user.name", "test"]);
    git(root, &["config", "commit.gpgsign", "false"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "initial"]);
    write(
        root,
        &[("src/routes/health.js", "module.exports = () => 1;")],
    );
    let (code, out, err) = run(root, &["--since", "main", "--tests"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "test/health.test.js\n");
}

#[test]
fn an_error_of_git_is_reported() {
    let dir = project(API);
    let (code, out, err) = run(dir.path(), &["--since", "main"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.starts_with("sugomi affected: "), "{err}");
}

#[test]
fn a_monorepo_is_followed_across_its_packages() {
    let dir = project(&[
        ("pnpm-workspace.yaml", "packages:\n  - packages/*\n"),
        (
            "packages/domain/package.json",
            r#"{ "name": "@acme/domain" }"#,
        ),
        ("packages/domain/src/invoice.ts", "export const total = 1;"),
        ("packages/api/package.json", r#"{ "name": "@acme/api" }"#),
        (
            "packages/api/src/invoices.ts",
            "import { total } from '@acme/domain/src/invoice';",
        ),
        (
            "packages/api/src/invoices.intg.spec.ts",
            "import './invoices';",
        ),
    ]);
    let (code, out, _) = run(dir.path(), &["--tests", "packages/domain/src/invoice.ts"]);
    assert_eq!(code, 0);
    assert_eq!(out, "packages/api/src/invoices.intg.spec.ts\n");
}

#[test]
fn help_and_usage() {
    let dir = project(&[]);
    let (code, out, _) = run(dir.path(), &["--help"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("--since <ref>") && out.ends_with(&format!("{}\n", sugomi::affected::USAGE))
    );
    for args in [&[][..], &["--nope"], &["--since"], &["src/a.js", "--since"]] {
        let (code, out, err) = run(dir.path(), args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        assert_eq!(err, format!("{}\n", sugomi::affected::USAGE), "{args:?}");
    }
}

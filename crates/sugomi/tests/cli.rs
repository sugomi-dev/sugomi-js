//! `sugomi` itself: its commands, its help and its version.

use std::path::Path;
use std::process::Command;

/// The exit code, standard output and standard error of `sugomi <args>` in `root`.
fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::cli::run(&args, root, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn help_lists_the_commands() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = run(dir.path(), &["--help"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("\n  affected "), "{out}");
    assert!(out.ends_with(&format!("{}\n", sugomi::cli::USAGE)), "{out}");
}

#[test]
fn version() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        run(dir.path(), &["--version"]),
        (0, "sugomi 0.0.0\n".to_string(), String::new())
    );
}

#[test]
fn without_a_command_it_prints_its_usage() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&[][..], &["--nope"]] {
        assert_eq!(
            run(dir.path(), args),
            (2, String::new(), format!("{}\n", sugomi::cli::USAGE)),
            "{args:?}"
        );
    }
}

#[test]
fn an_unknown_command_is_named() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        run(dir.path(), &["nope", "a.js"]),
        (
            2,
            String::new(),
            format!("sugomi: no command nope\n{}\n", sugomi::cli::USAGE)
        )
    );
}

#[test]
fn the_binary_runs_a_command_in_the_current_directory_with_its_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    for (path, source) in [
        ("src/db.js", "module.exports = {};"),
        ("test/db.test.js", "require('../src/db');"),
    ] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_sugomi"))
        .current_dir(dir.path())
        .args(["affected", "--tests", "src/db.js"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "test/db.test.js\n"
    );
    assert_eq!(output.status.code(), Some(0));
    let output = Command::new(env!("CARGO_BIN_EXE_sugomi"))
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

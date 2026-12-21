//! `sugomi dead` as a process: what prunr's own tests cannot run in theirs, because it reads
//! stdin, runs until stopped, or depends on the environment of the process.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A fixture of prunr's tests.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../prunr/tests/fixtures")
        .join(name)
}

/// `sugomi dead <args>` in `dir`, ready to be given an environment and run.
fn dead(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sugomi"));
    command.arg("dead").args(args).current_dir(dir);
    command
}

/// A copy of a fixture with its subdirectories, for commands that write to it.
fn copy(name: &str) -> tempfile::TempDir {
    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture(name), dir.path());
    dir
}

#[test]
fn lsp_serves_an_editor_on_stdio_until_it_exits() {
    let mut child = dead(&fixture("require-static"), &["lsp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for message in [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#,
        r#"{"jsonrpc":"2.0","method":"exit"}"#,
    ] {
        write!(stdin, "Content-Length: {}\r\n\r\n{message}", message.len()).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(r#""textDocumentSync""#), "{stdout}");
    assert!(
        stdout.contains("textDocument/publishDiagnostics"),
        "{stdout}"
    );
    assert!(stdout.contains("lib/unused.js"), "{stdout}");
}

#[test]
fn watch_checks_again_after_each_change_until_sugomi_json_is_gone() {
    let dir = copy("clean");
    let mut child = dead(dir.path(), &["--watch"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut next_line = || lines.next().unwrap().unwrap();
    assert_eq!(next_line(), "No findings.");
    std::fs::write(dir.path().join("orphan.js"), "module.exports = 1;\n").unwrap();
    assert_eq!(next_line(), "");
    assert_eq!(next_line(), "unused-file           orphan.js");
    assert_eq!(next_line(), "");
    assert_eq!(next_line(), "errors: 1, warnings: 0");
    std::fs::write(dir.path().join("sugomi.json"), "{").unwrap();
    assert_eq!(next_line(), "");
    assert!(next_line().starts_with("error: invalid sugomi.json"));
    std::fs::remove_file(dir.path().join("sugomi.json")).unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn since_without_git_is_an_error() {
    let dir = copy("clean");
    let output = dead(dir.path(), &["--since", "HEAD"])
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.starts_with("error: --since needs a git repository: "),
        "{stderr}"
    );
}

#[test]
fn fix_format_without_node_is_an_error() {
    let dir = copy("fix");
    let package = dir.path().join("node_modules/prettier");
    std::fs::create_dir_all(package.join("bin")).unwrap();
    std::fs::write(package.join("bin/prettier.cjs"), "").unwrap();
    std::fs::write(
        package.join("package.json"),
        r#"{ "bin": { "prettier": "bin/prettier.cjs" } }"#,
    )
    .unwrap();
    let output = dead(dir.path(), &["fix", "--format"])
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("error: cannot run node: "), "{stderr}");
}

#[test]
fn the_output_is_the_same_with_any_number_of_threads() {
    for name in ["example", "workspaces-pnpm", "script-entries", "vite-react"] {
        let output = |threads: Option<&str>| {
            let mut command = dead(&fixture(name), &[]);
            if let Some(threads) = threads {
                command.env("RAYON_NUM_THREADS", threads);
            }
            String::from_utf8(command.output().unwrap().stdout).unwrap()
        };
        assert_eq!(output(Some("1")), output(None), "{name}");
    }
}

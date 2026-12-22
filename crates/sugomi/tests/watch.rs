//! `sugomi check --watch`: the check again each time a file of the project changes.

use std::path::Path;
use std::time::{Duration, Instant};

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The exit code, standard output and standard error of `sugomi <args>` in `root`.
fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::cli::run(&args, root, false, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn watch_checks_again_when_a_file_of_the_project_changes() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "sugomi.json",
        r#"{ "layers": { "forbid": [{ "id": "pure", "from": "domain", "to": "service" }] } }"#,
    );
    write(dir.path(), "domain/a.ts", "");
    write(dir.path(), "service/b.ts", "");
    let root = dir.path().to_path_buf();
    let watching =
        std::thread::spawn(move || run(&root, &["check", "--watch", "--watch-runs", "1"]));
    // The watch starts at some point: a change before it is not seen, so the test changes a
    // file that changes no finding until the watch sees one.
    let start = Instant::now();
    while !watching.is_finished() && start.elapsed() < Duration::from_secs(30) {
        write(dir.path(), "README.md", "a change");
        std::thread::sleep(Duration::from_millis(400));
    }
    let (code, out, err) = watching.join().unwrap();
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (0, "No findings.\n\nno change: errors: 0, warnings: 0\n", "")
    );
}

#[test]
fn watch_goes_with_no_file_page_format_or_day_and_ends_without_sugomi_json() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["check", "--watch", "--file", "a.ts"][..],
        &["check", "--watch", "--html", "a.html"],
        &["check", "--watch", "--json"],
        &["check", "--watch", "--as-of", "2026-01-01"],
        &["check", "--watch", "--watch-runs", "many"],
        &["check", "--watch-runs", "1"],
    ] {
        let (code, _, err) = run(dir.path(), args);
        assert_eq!(code, 2, "{args:?}");
        assert!(err.starts_with("usage: sugomi check"), "{args:?}: {err}");
    }
    // Without sugomi.json there is nothing to check, and nothing to watch.
    let (code, out, err) = run(dir.path(), &["check", "--watch"]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (0, "No findings.\n", "")
    );
}

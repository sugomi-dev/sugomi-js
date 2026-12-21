//! `sugomi check --html`: the rules and where they stand, as a page for a human.

use std::path::Path;

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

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

const CONFIG: &str = r#"{ "decisions": [{ "id": "ADR-1", "title": "a" }, { "id": "ADR-2", "title": "b" }], "layers": {
    "forbid": [
        { "id": "ui-<pure>", "from": "ui", "to": "db", "why": "the UI asks the API", "decision": "ADR-1" },
        { "id": "only-why", "from": "x", "to": "db", "why": "w" },
        { "id": "only-decision", "from": "x", "to": "db", "decision": "ADR-2" },
        { "id": "soft", "level": "warn", "from": "api", "to": "db" },
        { "id": "bare", "from": "x", "to": "db" }
    ] } }"#;

#[test]
fn the_page_holds_the_rules_and_the_findings_check_printed() {
    let dir = project(&[
        ("sugomi.json", CONFIG),
        (
            "ui/a.js",
            "require('../db/q');\n// sugomi-allow ui-<pure>: a migration\nrequire('../db/r');",
        ),
        ("api/b.js", "require('../db/q');"),
        ("db/q.js", ""),
        ("db/r.js", ""),
    ]);
    let root = dir.path();
    let (code, out, err) = run(root, &["check", "--html", "report.html"]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert!(out.contains("errors: 1, warnings: 1"), "{out}");
    let page = std::fs::read_to_string(root.join("report.html")).unwrap();
    assert!(page.starts_with("<!DOCTYPE html>"));
    assert!(!page.contains("<script"));
    for part in [
        "<span class=\"error\">errors: 1</span>, <span class=\"warn\">warnings: 1</span>",
        "<td><code>ui-&lt;pure&gt;</code></td><td>layers forbid</td><td>error</td><td><code>ui</code></td><td>the UI asks the API (ADR-1)</td><td>1</td>",
        "<td>w</td><td>0</td>",
        "<td>ADR-2</td><td>0</td>",
        "<td><code>bare</code></td><td>layers forbid</td><td>error</td><td><code>x</code></td><td></td><td>0</td>",
        "<h2><code>soft</code></h2>",
        "<td class=\"warn\">warn</td><td><code>api/b.js:1</code></td>",
        "<h2>Allowed on purpose</h2>",
        "<td><code>ui/a.js:3</code></td><td><code>ui-&lt;pure&gt;</code></td><td>a migration</td>",
    ] {
        assert!(page.contains(part), "{part}\n{page}");
    }
    run(root, &["baseline"]);
    let (code, _, _) = run(root, &["check", "--html", "report.html", "--json"]);
    assert_eq!(code, 0);
    let page = std::fs::read_to_string(root.join("report.html")).unwrap();
    assert!(page.contains("<p class=\"clean\">No findings.</p>\n<p class=\"muted\">accepted by sugomi.baseline.json: 2</p>"), "{page}");
    assert!(!page.contains("Allowed on purpose") || page.contains("a migration"));
}

#[test]
fn html_is_for_the_whole_project_and_needs_a_file() {
    let dir = project(&[("sugomi.json", CONFIG), ("a.js", "")]);
    let root = dir.path();
    let usage = format!("{}\n", sugomi::check::usage());
    assert_eq!(run(root, &["check", "--html"]).2, usage);
    assert_eq!(
        run(root, &["check", "--html", "r.html", "--file", "a.js"]).2,
        usage
    );
    let (code, _, err) = run(root, &["check", "--html", "missing/r.html"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: missing/r.html: "), "{err}");
    std::fs::write(root.join("sugomi.json"), "{").unwrap();
    assert_eq!(run(root, &["check", "--html", "r.html"]).0, 2);
    assert!(!root.join("r.html").exists());
}

#[test]
fn a_finding_about_a_whole_file_has_no_line_on_the_page() {
    let dir = project(&[
        ("sugomi.json", r#"{ "governance": "closed" }"#),
        ("a.js", ""),
    ]);
    assert_eq!(run(dir.path(), &["check", "--html", "r.html"]).0, 1);
    let page = std::fs::read_to_string(dir.path().join("r.html")).unwrap();
    assert!(
        page.contains("<td><code>a.js</code></td><td>is governed by no rule</td>"),
        "{page}"
    );
}

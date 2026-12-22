//! `governance`: whether every source is some rule's responsibility.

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

const FILES: &[(&str, &str)] = &[
    ("src/domain/a.ts", ""),
    ("src/ui/b.ts", ""),
    ("src/http/c.ts", ""),
    ("src/legacy/d.ts", ""),
    ("src/build/e.ts", ""),
    ("scripts/f.ts", ""),
    ("README.md", ""),
];

fn with(config: &str) -> tempfile::TempDir {
    let mut files = FILES.to_vec();
    files.push(("sugomi.json", config));
    project(&files)
}

#[test]
fn closed_governance_reports_each_source_no_rule_governs() {
    let dir = with(
        r#"{ "governance": "closed",
             "layers": { "order": ["src/ui", "src/domain"], "cycles": [{ "roots": "src/legacy/**" }],
                         "forbid": [{ "from": "none/a", "to": "x" }], "allow": [{ "from": "none/b", "only": "x" }],
                         "reaching": [{ "from": "none/c", "to": "x" }],
                         "ignore": ["src/build/**"] },
             "conventions": { "rules": [{ "type": "presence", "roots": "src/http", "require": [] }] } }"#,
    );
    let (code, out, _) = run(dir.path(), &["check"]);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "scripts/f.ts is governed by no rule (governance)\n  why: governance is closed: each source \
         is some rule's responsibility, or ignored on purpose\n\nerrors: 1, warnings: 0\n"
    );
    run(dir.path(), &["baseline"]);
    let (code, out, _) = run(dir.path(), &["check"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "No findings.\naccepted by sugomi.baseline.json: 1\n")
    );
}

#[test]
fn governance_takes_a_level_and_is_open_unless_closed() {
    let warned = with(
        r#"{ "governance": { "mode": "closed", "level": "warn" }, "conventions": { "rules": [], "ignore": ["src/**"] } }"#,
    );
    let (code, out, _) = run(warned.path(), &["check", "--summary"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "    1  governance (warning)\n\nerrors: 0, warnings: 1\n")
    );
    for open in [
        r#"{ "governance": "open" }"#,
        r#"{ "governance": { "mode": "closed", "level": "off" } }"#,
        r#"{ "layers": {} }"#,
    ] {
        assert_eq!(run(with(open).path(), &["check"]).0, 0, "{open}");
    }
}

#[test]
fn governance_is_this_tree_s_alone_and_its_id_no_rule_s() {
    let preset = with(r#"{ "extends": "./preset.json" }"#);
    std::fs::write(
        preset.path().join("preset.json"),
        r#"{ "governance": "closed" }"#,
    )
    .unwrap();
    assert_eq!(
        run(preset.path(), &["check"]).0,
        0,
        "a preset cannot close the architecture"
    );
    let taken = with(r#"{ "layers": { "cycles": [{ "id": "governance", "roots": "src" }] } }"#);
    let (code, _, err) = run(taken.path(), &["check"]);
    assert_eq!(
        (code, err.as_str()),
        (
            2,
            "error: invalid sugomi.json: the id `governance` is the findings of governance, and \
             no rule may take it\n"
        )
    );
    let wrong = with(r#"{ "governance": "ajar" }"#);
    let (code, _, err) = run(wrong.path(), &["check"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("error: invalid sugomi.json: governance: "),
        "{err}"
    );
}

#[test]
fn the_modules_of_a_public_api_are_governed() {
    let dir = project(&[
        ("scripts/f.ts", ""),
        ("tools/g.ts", ""),
        (
            "sugomi.json",
            r#"{ "governance": "closed",
                 "layers": { "publicApi": [{ "modules": "scripts", "entry": ["index.ts"] }] } }"#,
        ),
    ]);
    let (code, out, _) = run(dir.path(), &["check"]);
    assert_eq!(code, 1);
    assert!(
        out.starts_with("tools/g.ts is governed by no rule"),
        "{out}"
    );
    assert!(!out.contains("scripts/f.ts"), "{out}");
}

#[test]
fn the_files_of_a_tag_are_governed() {
    let dir = project(&[
        ("ui/a.ts", ""),
        ("tools/g.ts", ""),
        (
            "sugomi.json",
            r#"{ "governance": "closed", "layers": { "tags": { "ui": ["type:ui"] } } }"#,
        ),
    ]);
    let (code, out, _) = run(dir.path(), &["check"]);
    assert_eq!(code, 1);
    assert!(
        out.starts_with("tools/g.ts is governed by no rule"),
        "{out}"
    );
    assert!(!out.contains("ui/a.ts"), "{out}");
}

#[test]
fn the_files_codeowners_gives_owners_are_governed_by_owners() {
    let dir = project(&[
        ("ui/a.ts", ""),
        ("tools/g.ts", ""),
        (".github/CODEOWNERS", "ui/ @ui\n"),
        (
            "sugomi.json",
            r#"{ "governance": "closed", "layers": { "owners": {} } }"#,
        ),
    ]);
    let (code, out, _) = run(dir.path(), &["check"]);
    assert_eq!(code, 1);
    assert!(
        out.starts_with("tools/g.ts is governed by no rule"),
        "{out}"
    );
    assert!(!out.contains("ui/a.ts"), "{out}");
}

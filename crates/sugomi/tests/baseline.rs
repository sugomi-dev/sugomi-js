//! The baseline: `sugomi baseline` accepts the findings of now, the checks and the hooks leave
//! them out, and `sugomi init --from archwarden` translates archwarden's.

use std::path::Path;

use serde_json::{Value, json};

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

const CONFIG: &str = r#"{
    "layers": { "forbid": [{ "id": "pure", "from": "domain", "to": "service" }] },
    "conventions": { "rules": [{ "type": "presence", "id": "readme", "roots": "pkg/*", "require": ["README.md"] }] }
}"#;

fn broken() -> tempfile::TempDir {
    project(&[
        ("sugomi.json", CONFIG),
        ("domain/a.ts", "import '../service/b';"),
        ("service/b.ts", ""),
        ("pkg/one/index.ts", ""),
    ])
}

#[test]
fn a_baseline_accepts_what_breaks_now_and_the_checks_fail_only_on_what_is_new() {
    let dir = broken();
    let root = dir.path();
    assert_eq!(run(root, &["check"]).0, 1);
    let (code, out, _) = run(root, &["baseline"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "sugomi.baseline.json accepts 2 findings, by rule and file; 2 have no note: \
             write in each why it is accepted.\n"
        )
    );
    assert_eq!(
        run(root, &["check"]),
        (
            0,
            "No findings.\naccepted by sugomi.baseline.json: 2\n".into(),
            String::new()
        )
    );
    assert_eq!(
        run(root, &["layers"]).1,
        "No findings.\naccepted by sugomi.baseline.json: 1\n"
    );
    assert_eq!(
        run(root, &["conventions", "--summary"]).1,
        "\nerrors: 0, warnings: 0\naccepted by sugomi.baseline.json: 1\n"
    );
    let (_, out, _) = run(root, &["check", "--json"]);
    assert_eq!(
        out,
        "{\"findings\":[],\"baseline\":{\"accepted\":2,\"gone\":0}}\n"
    );
    let (_, out, _) = run(root, &["check", "--file", "domain/a.ts", "--json"]);
    assert_eq!(
        out,
        "{\"findings\":[],\"baseline\":{\"accepted\":1,\"gone\":null}}\n"
    );
    // Something new fails; debt paid is said to be gone.
    std::fs::write(root.join("domain/c.ts"), "import '../service/b';").unwrap();
    std::fs::write(root.join("pkg/one/README.md"), "").unwrap();
    let (code, out, _) = run(root, &["check"]);
    assert_eq!(code, 1);
    assert!(
        out.ends_with(
            "errors: 1, warnings: 0\naccepted by sugomi.baseline.json: 1; 1 no longer occur, run \
             `sugomi baseline` to update it\n"
        ),
        "{out}"
    );
    // Run again, it drops what is gone and keeps the note of what stays.
    let mut baseline: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("sugomi.baseline.json")).unwrap())
            .unwrap();
    baseline["accepted"][0]["note"] = json!("the old way, until the rewrite");
    std::fs::write(root.join("sugomi.baseline.json"), baseline.to_string()).unwrap();
    let (_, out, _) = run(root, &["baseline"]);
    assert_eq!(
        out,
        "sugomi.baseline.json accepts 2 findings, by rule and file (it had 2); 1 has no \
         note: write in each why it is accepted.\n"
    );
    let baseline: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("sugomi.baseline.json")).unwrap())
            .unwrap();
    assert_eq!(
        baseline,
        json!({"accepted": [
            {"rule": "pure", "file": "domain/a.ts", "finding": "imports service/b.ts",
             "note": "the old way, until the rewrite"},
            {"rule": "pure", "file": "domain/c.ts", "finding": "imports service/b.ts"}
        ]})
    );
}

#[test]
fn the_hooks_leave_the_baseline_out() {
    let dir = broken();
    let root = dir.path();
    run(root, &["baseline"]);
    let write = json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
        "tool_input": {"file_path": root.join("domain/a.ts").to_str().unwrap(), "content": "import '../service/b';"}});
    assert_eq!(sugomi::hook::answer(root, &write.to_string()), None);
    for (git, args) in [
        ("init", &["-q"][..]),
        ("add", &["."][..]),
        ("commit", &["-qm", "x"][..]),
    ] {
        let status = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
                git,
            ])
            .args(args)
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success());
    }
    std::fs::write(root.join("domain/a.ts"), "import '../service/b';\n").unwrap();
    assert_eq!(
        sugomi::hook::answer(root, r#"{"hook_event_name": "Stop"}"#),
        None
    );
    std::fs::write(root.join("sugomi.baseline.json"), "nope").unwrap();
    let answer = sugomi::hook::answer(root, &write.to_string()).unwrap();
    assert!(
        answer["systemMessage"]
            .as_str()
            .unwrap()
            .starts_with("sugomi did not check this write: sugomi.baseline.json: ")
    );
    assert_eq!(
        sugomi::hook::answer(root, r#"{"hook_event_name": "Stop"}"#),
        None
    );
}

#[test]
fn baseline_says_how_to_call_it_and_what_it_cannot_do() {
    let dir = broken();
    assert_eq!(
        run(dir.path(), &["baseline", "x"]),
        (2, String::new(), format!("{}\n", sugomi::baseline::USAGE))
    );
    assert!(
        run(dir.path(), &["baseline", "--help"])
            .1
            .contains("fail only on what is new")
    );
    std::fs::write(dir.path().join("sugomi.baseline.json"), "[]").unwrap();
    let (code, _, err) = run(dir.path(), &["baseline"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: sugomi.baseline.json: "), "{err}");
    assert_eq!(
        run(dir.path(), &["check"]).0,
        2,
        "a broken baseline is an error of the check"
    );
}

#[test]
fn init_translates_the_baseline_of_archwarden() {
    let config = r#"{ "rules": [{ "type": "import-boundary", "id": "pure", "from": "domain/**", "forbid_import_from": ["service/**"] }] }"#;
    let accepted = r#"{ "version": 0, "accepted": [{ "rule": "pure", "path": "domain/a.ts", "note": "legacy" }] }"#;
    let dir = project(&[
        ("arch.config.json", config),
        (".archwarden/baseline.json", accepted),
        ("domain/a.ts", "import '../service/b';"),
        ("service/b.ts", ""),
    ]);
    let (code, out, _) = run(dir.path(), &["init", "--from", "archwarden"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(
            "Wrote the 1 findings .archwarden/baseline.json accepts in sugomi.baseline.json.\n"
        ),
        "{out}"
    );
    assert_eq!(run(dir.path(), &["check"]).0, 0);
    // It writes over neither sugomi.json nor a baseline that exists.
    std::fs::remove_file(dir.path().join("sugomi.json")).unwrap();
    let (code, _, err) = run(dir.path(), &["init", "--from", "archwarden"]);
    assert_eq!(
        (code, err.as_str()),
        (2, "error: sugomi.baseline.json exists already\n")
    );
    std::fs::write(dir.path().join(".archwarden/baseline.json"), "nope").unwrap();
    assert_eq!(run(dir.path(), &["init", "--from", "archwarden"]).0, 2);
}

#[test]
fn a_dry_run_says_what_the_baseline_would_accept_and_drop_and_writes_nothing() {
    let dir = broken();
    let root = dir.path();
    let (code, out, _) = run(root, &["baseline", "--dry-run"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("sugomi.baseline.json would accept 2 findings, and drop 0:\n  + "),
        "{out}"
    );
    assert!(!root.join("sugomi.baseline.json").exists());
    run(root, &["baseline"]);
    let (_, out, _) = run(root, &["baseline", "--dry-run"]);
    assert_eq!(
        out,
        "sugomi.baseline.json would accept 2 findings, and drop 0: it is up to date.\n"
    );
    std::fs::write(
        root.join("sugomi.baseline.json"),
        r#"{ "accepted": [{ "rule": "gone", "file": "x.ts" }] }"#,
    )
    .unwrap();
    let (_, out, _) = run(root, &["baseline", "--dry-run"]);
    assert!(
        out.starts_with("sugomi.baseline.json would accept 2 findings, and drop 1:\n"),
        "{out}"
    );
    assert!(out.ends_with("  - gone x.ts\n"), "{out}");
    assert_eq!(
        std::fs::read_to_string(root.join("sugomi.baseline.json")).unwrap(),
        r#"{ "accepted": [{ "rule": "gone", "file": "x.ts" }] }"#
    );
}

#[test]
fn a_baseline_with_every_note_written_says_nothing_more() {
    let dir = broken();
    let root = dir.path();
    let notes = json!({"accepted": [
        {"rule": "pure", "file": "domain/a.ts", "note": "until the rewrite"},
        {"rule": "readme", "file": "pkg/one", "note": "an internal package"}
    ]});
    std::fs::write(root.join("sugomi.baseline.json"), notes.to_string()).unwrap();
    let (code, out, _) = run(root, &["baseline"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "sugomi.baseline.json accepts 2 findings, by rule and file (it had 2).\n"
        )
    );
}

fn git(root: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

#[test]
fn a_ratchet_fails_when_the_baseline_grew_since_a_ref_and_counts_what_was_paid_off() {
    let dir = broken();
    let root = dir.path();
    let ratchet = |reference: &str| run(root, &["baseline", "--ratchet", reference]);
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "before the baseline"]);
    git(root, &["branch", "base"]);
    run(root, &["baseline"]);
    assert_eq!(
        ratchet("base"),
        (
            0,
            "sugomi.baseline.json is new since base: nothing to compare.\n".into(),
            String::new()
        )
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "the baseline"]);
    git(root, &["branch", "-f", "base"]);
    assert_eq!(
        ratchet("base").1,
        "sugomi.baseline.json did not grow since base: 0 paid off, 2 left.\n"
    );

    std::fs::create_dir_all(root.join("pkg/two")).unwrap();
    std::fs::write(root.join("pkg/two/index.ts"), "").unwrap();
    run(root, &["baseline"]);
    assert_eq!(
        ratchet("base"),
        (
            1,
            "sugomi.baseline.json grew since base: 1 entry was added. Fix a new finding rather \
             than accept it.\n  + readme pkg/two\n"
                .into(),
            String::new()
        )
    );

    std::fs::create_dir_all(root.join("pkg/three")).unwrap();
    std::fs::write(root.join("pkg/three/index.ts"), "").unwrap();
    run(root, &["baseline"]);
    assert_eq!(
        ratchet("base").1,
        "sugomi.baseline.json grew since base: 2 entries were added. Fix a new finding rather \
         than accept it.\n  + readme pkg/three\n  + readme pkg/two\n"
    );

    std::fs::write(root.join("domain/a.ts"), "").unwrap();
    std::fs::remove_dir_all(root.join("pkg/two")).unwrap();
    std::fs::remove_dir_all(root.join("pkg/three")).unwrap();
    run(root, &["baseline"]);
    assert_eq!(
        ratchet("base").1,
        "sugomi.baseline.json did not grow since base: 1 paid off, 1 left.\n"
    );
    std::fs::remove_file(root.join("sugomi.baseline.json")).unwrap();
    assert_eq!(
        ratchet("base").1,
        "sugomi.baseline.json did not grow since base: 2 paid off, 0 left.\n"
    );

    let (code, out, err) = ratchet("nope");
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.starts_with("error: "), "{err}");
    assert_eq!(
        run(root, &["baseline", "--ratchet"]),
        (2, String::new(), format!("{}\n", sugomi::baseline::USAGE))
    );
}

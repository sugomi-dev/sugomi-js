//! `// sugomi-allow[ <rule>]: reason`: a deliberate exception, never hidden.

use std::path::Path;

use serde_json::json;

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn run(root: &Path, args: &[&str], stdin: &str) -> (u8, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::check::run(&args, root, &mut stdin.as_bytes(), &mut out, &mut err);
    (code, String::from_utf8(out).unwrap())
}

const CONFIG: &str =
    r#"{ "layers": { "forbid": [{ "id": "pure", "from": "domain", "to": "service" }] } }"#;
const ALLOWED: &str =
    "// sugomi-allow pure: the old way, until the rewrite\nimport '../service/b';\n";

#[test]
fn an_allowed_finding_passes_and_is_listed_apart_with_its_reason() {
    let dir = project(&[
        ("sugomi.json", CONFIG),
        ("domain/a.ts", ALLOWED),
        ("domain/c.ts", "// sugomi-allow:\nimport '../service/b';\n"),
        ("service/b.ts", ""),
    ]);
    let root = dir.path();
    let (code, out) = run(root, &["--paths", "domain/a.ts"], "");
    assert_eq!(
        (code, out.as_str()),
        (
            1,
            "No findings.\nallowed on purpose: 1\n  domain/a.ts:2 pure (the old \
             way, until the rewrite)\n"
        ),
        "the marker without a reason allows nothing, so c.ts still fails"
    );
    let (_, out) = run(root, &["--json"], "");
    let out: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["findings"].as_array().unwrap().len(), 1);
    assert_eq!(out["allowed"][0]["file"], json!("domain/a.ts"));
    assert_eq!(
        out["allowed"][0]["reason"],
        json!("the old way, until the rewrite")
    );
    let (_, out) = run(root, &["--github"], "");
    assert!(
        out.contains(
            "::notice file=domain/a.ts,line=2,title=pure (allowed)::the old way, until the rewrite\n"
        ),
        "{out}"
    );
    std::fs::remove_file(root.join("domain/c.ts")).unwrap();
    assert_eq!(run(root, &["--summary"], "").0, 0);
}

#[test]
fn the_text_about_to_be_written_carries_its_own_markers() {
    let dir = project(&[("sugomi.json", CONFIG), ("service/b.ts", "")]);
    let root = dir.path();
    let (code, out) = run(root, &["--file", "domain/a.ts", "--stdin"], ALLOWED);
    assert_eq!(code, 0, "{out}");
    let write = |content: &str| {
        json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
            "tool_input": {"file_path": root.join("domain/a.ts").to_str().unwrap(), "content": content}})
        .to_string()
    };
    assert_eq!(sugomi::hook::answer(root, &write(ALLOWED)), None);
    let denied = sugomi::hook::answer(root, &write("import '../service/b';\n")).unwrap();
    assert_eq!(
        denied["hookSpecificOutput"]["permissionDecision"],
        json!("deny")
    );
}

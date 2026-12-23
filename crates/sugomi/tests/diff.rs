//! `sugomi diff --since <ref>`: what a branch changed in the module graph.

use std::path::Path;

use serde_json::{Value, json};

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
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

fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = std::iter::once("diff")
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

/// A repository whose branch `base` is the project before a change, and whose working tree is
/// after it: a loop between src/a and src/b, src/c no longer importing src/b, and domain/d
/// importing a new file of service, which a rule forbids, in a folder with no README.
fn changed() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "sugomi.json",
        r#"{ "layers": { "forbid": [{ "id": "pure", "from": "domain", "to": "service" }] },
             "conventions": { "rules": [{ "type": "presence", "id": "readme", "roots": "*", "require": ["README.md"] }],
                              "ignore": ["src/**", "domain/**"] } }"#,
    );
    write(root, "src/a.ts", "import './b';");
    write(root, "src/b.ts", "");
    write(root, "src/c.ts", "import './b';");
    write(root, "domain/d.ts", "");
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "before"]);
    git(root, &["branch", "base"]);
    write(root, "src/b.ts", "import './a';");
    write(root, "src/c.ts", "");
    write(root, "domain/d.ts", "import '../service/s';");
    write(root, "service/s.ts", "");
    dir
}

#[test]
fn the_imports_loops_findings_and_instability_a_branch_added() {
    let dir = changed();
    let (code, out, err) = run(dir.path(), &["--since", "base"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "The module graph since base:\n\
         \nimports added (2):\n  domain/d.ts → service/s.ts\n  src/b.ts → src/a.ts\n\
         \nimports removed (1):\n  src/c.ts → src/b.ts\n\
         \nnew import loops (1):\n  src/a.ts, src/b.ts\n\
         \nnew findings (2):\n  domain/d.ts:1 imports service/s.ts (pure)\n\
         \x20 service misses README.md (readme)\n\
         \nmore unstable modules (2):\n\
         \x20 domain/d.ts: I 0.00 → 1.00 (Ca 0 → 0, Ce 0 → 1)\n\
         \x20 src/b.ts: I 0.00 → 0.50 (Ca 2 → 1, Ce 0 → 1)\n"
    );
}

#[test]
fn a_depth_compares_folders_and_markdown_and_json_are_for_a_pull_request_and_a_program() {
    let dir = changed();
    let (_, out, _) = run(dir.path(), &["--since", "base", "--depth", "1"]);
    assert!(
        out.starts_with("The module graph since base:\n\nimports added (1):\n  domain → service\n\nnew findings (2):\n"),
        "{out}"
    );
    let (_, out, _) = run(
        dir.path(),
        &["--since", "base", "--depth", "1", "--markdown"],
    );
    assert_eq!(
        out,
        "### The module graph since `base`\n\
         \n**Imports added (1)**\n\n- `domain` → `service`\n\
         \n**New findings (2)**\n\n- `domain/d.ts:1` imports service/s.ts (pure)\n\
         - `service` misses README.md (readme)\n\
         \n**More unstable modules (1)**\n\n- `domain`: I 0.00 → 1.00 (Ca 0 → 0, Ce 0 → 1)\n"
    );
    let (_, out, _) = run(dir.path(), &["--since", "base", "--json"]);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["since"], "base");
    assert_eq!(
        report["imports"]["removed"],
        json!([{"from": "src/c.ts", "to": "src/b.ts"}])
    );
    assert_eq!(report["loops"], json!([["src/a.ts", "src/b.ts"]]));
    assert_eq!(report["findings"][0]["rule"], "pure");
    assert_eq!(report["findings"][0]["line"], 1);
    assert_eq!(
        report["unstable"][1],
        json!({"module": "src/b.ts",
               "before": {"ca": 2, "ce": 0, "instability": 0.0},
               "after": {"ca": 1, "ce": 1, "instability": 0.5}})
    );
}

#[test]
fn a_branch_that_changed_no_import_says_so() {
    let dir = changed();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "after"]);
    let (code, out, _) = run(dir.path(), &["--since", "HEAD"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "Nothing changed in the module graph since HEAD.\n")
    );
    let (_, out, _) = run(dir.path(), &["--since", "HEAD", "--markdown"]);
    assert_eq!(
        out,
        "### The module graph since `HEAD`\n\nNothing changed.\n"
    );
}

#[test]
fn help_and_wrong_arguments() {
    let dir = changed();
    let (code, out, _) = run(dir.path(), &["--help"]);
    assert_eq!(code, 0);
    assert!(
        out.ends_with(&format!("{}\n", sugomi::diff::USAGE)),
        "{out}"
    );
    for args in [
        &[][..],
        &["--since"][..],
        &["--since", "base", "--json", "--markdown"][..],
        &["--since", "base", "--nope"][..],
    ] {
        assert_eq!(
            run(dir.path(), args),
            (2, String::new(), format!("{}\n", sugomi::diff::USAGE)),
            "{args:?}"
        );
    }
    assert_eq!(
        run(dir.path(), &["--since", "base", "--depth", "0"]).2,
        "error: --depth must be a whole number from 1: 0\n"
    );
    let (code, out, err) = run(dir.path(), &["--since", "nope"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.starts_with("error: "), "{err}");
}

#[test]
fn fail_on_names_what_blocks_and_exits_1_after_the_full_report() {
    let dir = changed();
    let (code, out, err) = run(
        dir.path(),
        &["--since", "base", "--fail-on", "loops,findings"],
    );
    assert_eq!((code, err.as_str()), (1, ""));
    assert!(out.starts_with("The module graph since base:\n"), "{out}");
    assert!(
        out.ends_with(
            "\x20 src/b.ts: I 0.00 → 0.50 (Ca 2 → 1, Ce 0 → 1)\n\
             \nBlocks (--fail-on): new import loops (1), new findings (2).\n"
        ),
        "{out}"
    );
    let (code, out, _) = run(
        dir.path(),
        &[
            "--since",
            "base",
            "--depth",
            "1",
            "--markdown",
            "--fail-on",
            "imports,unstable,loops",
        ],
    );
    assert_eq!(code, 1);
    assert!(
        out.ends_with(
            "\n**Blocks (`--fail-on`):** imports added (1), more unstable modules (1).\n"
        ),
        "{out}"
    );
    let (code, out, _) = run(
        dir.path(),
        &["--since", "base", "--json", "--fail-on", "loops"],
    );
    assert_eq!(code, 1);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["blocks"], json!(["loops"]));
    // At depth 1 there is no loop: nothing listed gained anything, so it passes.
    let (code, out, _) = run(
        dir.path(),
        &[
            "--since",
            "base",
            "--depth",
            "1",
            "--json",
            "--fail-on",
            "loops",
        ],
    );
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["blocks"], json!([]));
    let (code, out, _) = run(
        dir.path(),
        &["--since", "base", "--depth", "1", "--fail-on", "loops"],
    );
    assert_eq!(code, 0);
    assert!(!out.contains("Blocks"), "{out}");
    // Without --fail-on the JSON keeps its shape.
    let (_, out, _) = run(dir.path(), &["--since", "base", "--json"]);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert!(report.get("blocks").is_none(), "{out}");
}

#[test]
fn fail_on_takes_only_the_sections_of_the_report() {
    let dir = changed();
    assert_eq!(
        run(dir.path(), &["--since", "base", "--fail-on", "loops,nope"]),
        (
            2,
            String::new(),
            "error: --fail-on takes imports, loops, findings and unstable, separated by commas: loops,nope\n"
                .to_string()
        )
    );
    assert_eq!(
        run(dir.path(), &["--since", "base", "--fail-on"]).2,
        "error: --fail-on takes imports, loops, findings and unstable, separated by commas: \n"
    );
}

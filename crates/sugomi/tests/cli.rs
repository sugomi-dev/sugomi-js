//! `sugomi` itself: its commands, its help and its version.

use std::path::Path;
use std::process::Command;

/// The exit code, standard output and standard error of `sugomi <args>` in `root`.
fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    run_colored(root, args, false)
}

/// `run`, for a terminal that shows colors when `color`.
fn run_colored(root: &Path, args: &[&str], color: bool) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::cli::run(&args, root, color, &mut out, &mut err);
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
    for command in [
        "affected",
        "agent-guide",
        "check",
        "conventions",
        "dead",
        "decisions",
        "describe",
        "doctor",
        "env",
        "explain",
        "hook",
        "hooks",
        "hotspots",
        "layers",
        "licenses",
        "map",
        "mcp",
        "metrics",
        "scaffold",
        "schema",
    ] {
        assert!(out.contains(&format!("\n  {command} ")), "{command}: {out}");
    }
    assert!(out.ends_with(&format!("{}\n", sugomi::cli::USAGE)), "{out}");
}

#[test]
fn version() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        run(dir.path(), &["--version"]),
        (
            0,
            format!("sugomi {}\n", env!("CARGO_PKG_VERSION")),
            String::new()
        )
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

/// A fixture of one of the tools whose crate sugomi runs.
fn fixture(tool: &str, name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(tool)
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn dead_is_prunr_and_checks_when_no_subcommand_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let check = run(dir.path(), &["dead", "check"]);
    assert_eq!(check.0, 2);
    assert!(
        check.2.contains("`sugomi dead init` creates one"),
        "{}",
        check.2
    );
    assert_eq!(run(dir.path(), &["dead"]), check);
    assert_eq!(
        run(dir.path(), &["dead", "--json"]),
        run(dir.path(), &["dead", "check", "--json"])
    );
    let (code, out, err) = run(&fixture("prunr", "clean"), &["dead"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, run(&fixture("prunr", "clean"), &["dead", "check"]).1);
    // Its other subcommands are passed as they are.
    let (code, _, err) = run(dir.path(), &["dead", "fix", "--nope"]);
    assert_eq!((code, err), (2, format!("{}\n", prunr::cli::USAGE)));
}

#[test]
fn map_is_modmap_and_env_is_envdrift() {
    let (code, out, _) = run(&fixture("modmap", "monorepo"), &["map", "--help"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("sugomi map draws"), "{out}");
    let (code, out, _) = run(&fixture("envdrift", "commonjs-api"), &["env"]);
    assert_eq!(code, 1);
    assert!(out.starts_with("Missing from .env.example"), "{out}");
    assert!(!out.contains('\x1b'), "{out}");
    let (_, colored, _) = run_colored(&fixture("envdrift", "commonjs-api"), &["env"], true);
    assert!(colored.contains('\x1b'), "{colored}");
}

#[test]
fn the_binary_runs_env_and_map_in_the_current_directory() {
    let output = Command::new(env!("CARGO_BIN_EXE_sugomi"))
        .current_dir(fixture("envdrift", "commonjs-api"))
        .args(["env"])
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(out.starts_with("Missing from .env.example"), "{out}");
    assert!(!out.contains('\x1b'), "{out}");
    assert_eq!(output.status.code(), Some(1));

    let dir = fixture("modmap", "commonjs-api");
    let output = Command::new(env!("CARGO_BIN_EXE_sugomi"))
        .current_dir(&dir)
        .args(["map", "--print"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        run(&dir, &["map", "--print"]).1
    );
}

#[test]
fn schema_prints_the_published_schema_of_sugomi_json() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = run(dir.path(), &["schema"]);
    assert_eq!((code, err.as_str()), (0, ""));
    let published =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("schema.json")).unwrap();
    assert_eq!(
        out, published,
        "run `cargo run -p sugomi -- schema > crates/sugomi/schema.json`"
    );
    let schema: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(schema["title"], "sugomi.json");
    let sections: Vec<&String> = schema["properties"].as_object().unwrap().keys().collect();
    assert_eq!(
        sections,
        [
            "$schema",
            "extends",
            "conventions",
            "decisions",
            "governance",
            "dead",
            "env",
            "layers",
            "licenses",
            "metrics"
        ]
    );
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(
        schema.get("required"),
        None,
        "each command needs only its own section"
    );
    assert_eq!(schema["properties"]["dead"]["$ref"], "#/$defs/Config");
    assert_eq!(
        schema["$defs"]["Config"]["required"],
        serde_json::json!(["entries"])
    );
}

#[test]
fn schema_takes_no_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = run(dir.path(), &["schema", "x"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert_eq!(err, "usage: sugomi schema\n");
}

#[test]
fn layers_checks_the_imports_against_the_layers() {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "sugomi.json",
        r#"{ "layers": { "order": ["service", "domain"] } }"#,
    );
    write("service/a.js", "");
    write("domain/b.js", "require('../service/a');");
    let (code, out, err) = run(dir.path(), &["layers", "--json"]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert!(
        out.contains("\"message\":\"imports service/a.js, above it"),
        "{out}"
    );
}

fn decided() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("sugomi.json"),
        r#"{
            "decisions": [
                {
                    "id": "ADR-1", "title": "The domain is pure", "status": "accepted",
                    "why": "it is published", "link": "docs/adr/1.md", "supersedes": "ADR-0",
                    "enforcement": "layers", "notYet": "later", "scope": ["domain", "lib"],
                    "alternatives": [
                        { "option": "axios in the domain", "whyNot": "consumers inherit it", "refusedBy": "pure" },
                        { "option": "a shared kernel", "whyNot": "everything goes there" }
                    ]
                },
                { "id": "ADR-2", "title": "Reviews keep naming", "whyNotEnforceable": "taste" },
                { "id": "ADR-3", "title": "Nothing yet" }
            ],
            "layers": { "forbid": [
                { "id": "pure", "from": "domain", "packages": ["axios"], "decision": "ADR-1" },
                { "id": "pure-fs", "from": "domain", "packages": ["fs"], "decision": "ADR-1" },
                { "id": "loose", "from": "domain", "packages": ["got"] }
            ] },
            "conventions": { "rules": [
                { "type": "presence", "id": "declared", "roots": "domain", "require": [], "decision": "ADR-1" },
                { "type": "presence", "id": "free", "roots": "domain", "require": [] }
            ] }
        }"#,
    )
    .unwrap();
    std::fs::create_dir(dir.path().join("domain")).unwrap();
    std::fs::write(dir.path().join("domain/a.js"), "").unwrap();
    dir
}

#[test]
fn decisions_lists_each_decision_with_the_rules_that_keep_it() {
    assert_eq!(
        run(decided().path(), &["decisions"]),
        (
            0,
            "ADR-1  The domain is pure [accepted]\n  kept by pure, pure-fs, declared\n\
             ADR-2  Reviews keep naming\n  no rule can keep it: taste\n\
             ADR-3  Nothing yet\n  no rule keeps it\n"
                .into(),
            String::new()
        )
    );
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        run(dir.path(), &["decisions"]),
        (0, "No decisions.\n".into(), String::new())
    );
}

#[test]
fn decisions_shows_one_in_full() {
    assert_eq!(
        run(decided().path(), &["decisions", "ADR-1"]).1,
        "ADR-1  The domain is pure [accepted]\n  kept by pure, pure-fs, declared\n\
         \x20 why: it is published\n  link: docs/adr/1.md\n  supersedes: ADR-0\n\
         \x20 enforcement: layers\n  not yet: later\n  scope: domain, lib\n\
         \x20 rejected: axios in the domain: consumers inherit it (refused by pure)\n\
         \x20 rejected: a shared kernel: everything goes there\n"
    );
    assert_eq!(
        run(decided().path(), &["decisions", "ADR-3"]).1,
        "ADR-3  Nothing yet\n  no rule keeps it\n"
    );
    assert_eq!(
        run(decided().path(), &["decisions", "ADR-9"]),
        (
            2,
            String::new(),
            "error: sugomi.json declares no decision `ADR-9`\n".into()
        )
    );
}

#[test]
fn decisions_as_json() {
    let (code, out, _) = run(decided().path(), &["decisions", "--json"]);
    assert_eq!(code, 0);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        json["decisions"][0]["keptBy"],
        serde_json::json!(["pure", "pure-fs", "declared"])
    );
    assert_eq!(json["decisions"][1]["whyNotEnforceable"], "taste");
    assert_eq!(json["decisions"][2]["keptBy"], serde_json::json!([]));
    let (_, out, _) = run(decided().path(), &["decisions", "ADR-2", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["title"], "Reviews keep naming");
}

#[test]
fn decisions_errors_and_help() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&["decisions", "a", "b"][..], &["decisions", "--nope"]] {
        assert_eq!(
            run(dir.path(), args),
            (2, String::new(), format!("{}\n", sugomi::decisions::USAGE))
        );
    }
    std::fs::write(dir.path().join("sugomi.json"), r#"{ "decisions": {} }"#).unwrap();
    let (code, _, err) = run(dir.path(), &["decisions"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("error: invalid sugomi.json: decisions: "),
        "{err}"
    );
    let (code, out, _) = run(dir.path(), &["decisions", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("\"refusedBy\""), "{out}");
}

#[test]
fn conventions_checks_the_conventions() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("sugomi.json"),
        r#"{ "conventions": { "rules": [{ "type": "presence", "roots": ".", "require": ["README.md"] }] } }"#,
    )
    .unwrap();
    let (code, out, _) = run(dir.path(), &["conventions", "--json"]);
    assert_eq!(code, 1);
    assert!(out.contains("\"message\":\"misses README.md\""), "{out}");
}

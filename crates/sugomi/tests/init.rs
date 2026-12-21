//! `sugomi init --from archwarden`: sugomi.json from an archwarden config.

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

fn archwarden() -> Value {
    json!({
        "version": 0,
        "ignore": ["**/build/**"],
        "skip_dirs": { "prefixes": ["_", "__"], "globs": [], "scope": "structure" },
        "decisions": [
            { "id": "ADR-1", "title": "Layers", "why_not_enforceable": "taste", "scope": "src/**",
              "supersedes": ["ADR-0"], "alternatives": [{ "option": "flat", "why_not": "tangles" }] },
            { "id": "ADR-0", "title": "Old" }
        ],
        "modules": [
            { "id": "domain", "rules": [
                { "type": "structure", "id": "shape", "level": "error", "decision": "ADR-1",
                  "roots": ["src/*"], "allowed_subfolders": ["types"], "warn_subfolders": ["services"] },
                { "type": "import-boundary", "id": "pure", "level": "error", "why": "no I/O",
                  "from": ["src/domain/**"], "forbid_import_from": ["src/http/**"],
                  "forbid_import_from_packages": ["axios"], "except": ["src/http/types/**"],
                  "except_from": ["**/*.spec.ts"], "include_type_only": false },
                { "type": "import-boundary", "id": "both", "level": "warning",
                  "from": "src/ui/**", "forbid_import_from": ["src/db/**"], "forbid_reaching": ["src/db/**"],
                  "when_declaring": ["use client"], "when_not_declaring": ["use server"] }
            ] },
            { "id": "empty" }
        ],
        "rules": [
            { "type": "import-boundary", "id": "door", "level": "error", "from": ["src/tools/**"],
              "only_import_from": ["src/tools/**"], "except_from": ["**/*.mock.ts"], "include_type_only": false },
            { "type": "import-boundary", "id": "far", "level": "error", "from": ["apps/*/src/**"],
              "forbid_reaching": ["apps/*/src/**"], "except": ["apps/web/**"] },
            { "type": "import-cycle", "id": "loops", "level": "error", "roots": ["src/**"], "include_type_only": true },
            { "type": "call-obligation", "id": "routes", "level": "error", "roots": ["src/http/**"],
              "file_pattern": "^get\\.ts$", "must_call": { "symbol": "route", "imported_from": "./route" } },
            { "type": "metadata", "id": "owned", "level": "error", "roots": ["src/**"],
              "one_of": { "remove_by": ["a"] }, "equals": { "team_name": "{{raw(dirname)}}" } }
        ]
    })
}

#[test]
fn an_archwarden_config_becomes_the_sections_of_sugomi_json() {
    let sections = sugomi::init::translate(&archwarden()).unwrap();
    assert_eq!(
        Value::Object(sections),
        json!({
            "decisions": [
                { "id": "ADR-1", "title": "Layers", "whyNotEnforceable": "taste", "scope": "src/**",
                  "supersedes": ["ADR-0"], "alternatives": [{ "option": "flat", "whyNot": "tangles" }] },
                { "id": "ADR-0", "title": "Old" }
            ],
            "layers": {
                "forbid": [
                    { "id": "pure", "level": "error", "why": "no I/O", "from": ["src/domain/**"],
                      "to": ["src/http/**"], "packages": ["axios"], "exceptFrom": ["**/*.spec.ts"],
                      "exceptTo": ["src/http/types/**"], "includeTypeOnly": false },
                    { "id": "both", "level": "warning", "from": "src/ui/**", "to": ["src/db/**"],
                      "whenDeclaring": ["use client"], "whenNotDeclaring": ["use server"] }
                ],
                "reaching": [
                    { "id": "both-reaching", "level": "warning", "from": "src/ui/**", "to": ["src/db/**"],
                      "whenDeclaring": ["use client"], "whenNotDeclaring": ["use server"] },
                    { "id": "far", "level": "error", "from": ["apps/*/src/**"], "to": ["apps/*/src/**"],
                      "exceptTo": ["apps/web/**"] }
                ],
                "allow": [
                    { "id": "door", "level": "error", "from": ["src/tools/**"], "only": ["src/tools/**"],
                      "exceptFrom": ["**/*.mock.ts"], "includeTypeOnly": false }
                ],
                "cycles": [{ "id": "loops", "level": "error", "roots": ["src/**"], "includeTypeOnly": true }],
                "ignore": ["**/build/**"]
            },
            "conventions": {
                "rules": [
                    { "type": "structure", "id": "shape", "level": "error", "decision": "ADR-1",
                      "roots": ["src/*"], "allowedSubfolders": ["types"], "warnSubfolders": ["services"] },
                    { "type": "call-obligation", "id": "routes", "level": "error", "roots": ["src/http/**"],
                      "filePattern": "^get\\.ts$", "mustCall": { "symbol": "route", "importedFrom": "./route" } },
                    { "type": "metadata", "id": "owned", "level": "error", "roots": ["src/**"],
                      "oneOf": { "remove_by": ["a"] }, "equals": { "team_name": "{{raw(dirname)}}" } }
                ],
                "skipDirs": { "prefixes": ["_", "__"], "globs": [] },
                "ignore": ["**/build/**"]
            }
        })
    );
}

#[test]
fn a_config_of_one_kind_of_rule_gets_only_its_section() {
    let layers = json!({ "rules": [{ "type": "import-cycle", "id": "loops", "roots": "src/**" }] });
    assert_eq!(
        Value::Object(sugomi::init::translate(&layers).unwrap()),
        json!({ "layers": { "cycles": [{ "id": "loops", "roots": "src/**" }] } })
    );
    let conventions = json!({ "rules": [{ "type": "presence", "id": "p", "roots": "src" }] });
    assert_eq!(
        Value::Object(sugomi::init::translate(&conventions).unwrap()),
        json!({ "conventions": { "rules": [{ "type": "presence", "id": "p", "roots": "src" }] } })
    );
    assert_eq!(sugomi::init::translate(&json!({})).unwrap().len(), 0);
    assert_eq!(
        sugomi::init::translate(&json!([])).unwrap_err(),
        "the archwarden config is not a JSON object"
    );
    assert_eq!(
        sugomi::init::translate(&json!({ "rules": [1] })).unwrap_err(),
        "a rule of the archwarden config is not an object"
    );
}

#[test]
fn init_writes_the_sections_beside_the_others_and_checks_that_they_load() {
    let config = archwarden().to_string();
    let dir = project(&[
        ("arch.config.json", &config),
        (
            "sugomi.json",
            r#"{ "dead": { "entry": ["src/index.ts"] } }"#,
        ),
    ]);
    let (code, out, err) = run(dir.path(), &["init", "--from", "archwarden"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.starts_with(
            "Wrote the decisions, layers, conventions of arch.config.json in sugomi.json."
        ),
        "{out}"
    );
    let written = std::fs::read_to_string(dir.path().join("sugomi.json")).unwrap();
    assert!(
        written.starts_with("{\n  \"dead\""),
        "the sections it had come first: {written}"
    );
    let (code, _, err) = run(dir.path(), &["init", "--from", "archwarden"]);
    assert_eq!(
        (code, err.as_str()),
        (2, "error: sugomi.json has a decisions section already\n")
    );
}

#[test]
fn init_prints_or_leaves_sugomi_json_alone_when_it_cannot_load() {
    let dir = project(&[(
        "aw.json",
        r#"{ "rules": [{ "type": "presence", "id": "p", "roots": "src" }] }"#,
    )]);
    let (code, out, _) = run(
        dir.path(),
        &[
            "init",
            "--config",
            "aw.json",
            "--from",
            "archwarden",
            "--print",
        ],
    );
    assert_eq!(code, 0);
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["conventions"]["rules"][0]["id"],
        "p"
    );
    assert!(!dir.path().join("sugomi.json").exists());
    // A rule archwarden has and sugomi does not: nothing is written.
    let unknown = r#"{ "rules": [{ "type": "frontmatter", "id": "f", "roots": "docs" }] }"#;
    let dir = project(&[("arch.config.json", unknown)]);
    let (code, _, err) = run(dir.path(), &["init", "--from", "archwarden"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("error: the translation does not load, so sugomi.json is unchanged: "),
        "{err}"
    );
    assert!(!dir.path().join("sugomi.json").exists());
    let dir = project(&[
        ("arch.config.json", unknown),
        ("sugomi.json", "{\"env\": {}}"),
    ]);
    assert_eq!(run(dir.path(), &["init", "--from", "archwarden"]).0, 2);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("sugomi.json")).unwrap(),
        "{\"env\": {}}"
    );
}

#[test]
fn init_says_what_it_cannot_read_or_write() {
    let dir = project(&[]);
    let (code, _, err) = run(dir.path(), &["init", "--from", "archwarden"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("error: ") && err.contains("arch.config.json"),
        "{err}"
    );
    let dir = project(&[("arch.config.json", "nope")]);
    assert_eq!(run(dir.path(), &["init", "--from", "archwarden"]).0, 2);
    let dir = project(&[("arch.config.json", "{}"), ("sugomi.json", "[]")]);
    let (_, _, err) = run(dir.path(), &["init", "--from", "archwarden"]);
    assert_eq!(err, "error: sugomi.json is not a JSON object\n");
    let dir = project(&[("arch.config.json", "{}"), ("sugomi.json/x", "")]);
    assert_eq!(run(dir.path(), &["init", "--from", "archwarden"]).0, 2);
    let usage = format!("{}\n", sugomi::init::USAGE);
    for args in [
        &["init"][..],
        &["init", "--from", "eslint"],
        &["init", "--from"],
        &["init", "--nope"],
    ] {
        assert_eq!(
            run(dir.path(), args),
            (2, String::new(), usage.clone()),
            "{args:?}"
        );
    }
    let (code, out, _) = run(dir.path(), &["init", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("import-boundary"), "{out}");
}

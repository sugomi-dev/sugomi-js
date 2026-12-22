//! `sugomi metrics`: the coupling of each module, as dependency-cruiser's `--metrics` reports it.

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
    let args: Vec<String> = std::iter::once("metrics")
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

/// app/main imports core/a and util/u; core/a imports core/b and util/u; main imports a package.
fn app() -> tempfile::TempDir {
    project(&[
        (
            "src/app/main.js",
            "require('../core/a');\nrequire('../util/u');\nrequire('lodash');\n",
        ),
        ("src/core/a.js", "require('./b');\nrequire('../util/u');\n"),
        ("src/core/b.js", "module.exports = 1;\n"),
        ("src/util/u.js", "module.exports = 2;\n"),
        ("index.js", "module.exports = 3;\n"),
    ])
}

#[test]
fn a_row_per_file_with_its_afferent_and_efferent_coupling_and_instability() {
    let dir = app();
    let (code, out, err) = run(dir.path(), &[]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "\
module           Ca  Ce  I
src/app/main.js   0   2  1.00
src/core/a.js     1   2  0.67
index.js          0   0  0.00
src/core/b.js     1   0  0.00
src/util/u.js     2   0  0.00
"
    );
}

#[test]
fn a_depth_makes_a_module_of_each_folder_that_many_levels_down() {
    let dir = app();
    let (code, out, _) = run(dir.path(), &["--depth", "2"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "\
module    Ca  Ce  I
src/app    0   2  1.00
src/core   1   1  0.50
.          0   0  0.00
src/util   2   0  0.00
"
    );
    // A folder scopes the report, and the depth counts from it.
    let (_, scoped, _) = run(dir.path(), &["src/", "--depth", "1"]);
    assert_eq!(scoped, out.replace(".          0   0  0.00\n", ""));
    let (_, one, _) = run(dir.path(), &["--depth", "1"]);
    assert_eq!(
        one,
        "module  Ca  Ce  I\n.        0   0  0.00\nsrc      0   0  0.00\n"
    );
}

#[test]
fn json_and_sort() {
    let dir = app();
    let (code, out, _) = run(dir.path(), &["src/core", "--json", "--sort", "ca"]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        report,
        json!({"modules": [
            {"module": "src/core/a.js", "ca": 1, "ce": 2, "instability": 0.67},
            {"module": "src/core/b.js", "ca": 1, "ce": 0, "instability": 0.0},
        ]})
    );
    let (_, out, _) = run(dir.path(), &["--sort", "ce", "--depth", "2"]);
    let order: Vec<&str> = out
        .lines()
        .skip(1)
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    assert_eq!(order, ["src/app", "src/core", ".", "src/util"]);
    let (_, out, _) = run(dir.path(), &["--sort", "i", "--depth", "2"]);
    assert!(out.starts_with("module    Ca  Ce  I\nsrc/app "), "{out}");
    let (_, out, _) = run(dir.path(), &["nowhere"]);
    assert_eq!(out, "No module under nowhere.\n");
}

#[test]
fn help_and_wrong_arguments() {
    let dir = app();
    let (code, out, _) = run(dir.path(), &["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("Packages are not modules"), "{out}");
    assert!(
        out.ends_with(&format!("{}\n", sugomi::metrics::USAGE)),
        "{out}"
    );
    for (args, error) in [
        (
            &["--depth", "0"][..],
            "error: --depth must be a whole number from 1: 0\n",
        ),
        (
            &["--depth"][..],
            "error: --depth must be a whole number from 1: \n",
        ),
        (&["--sort", "x"][..], "error: --sort takes ca, ce or i: x\n"),
        (&["--sort"][..], "error: --sort takes ca, ce or i: \n"),
    ] {
        assert_eq!(run(dir.path(), args), (2, String::new(), error.to_string()));
    }
    for args in [&["--nope"][..], &["a", "b"][..]] {
        assert_eq!(
            run(dir.path(), args),
            (2, String::new(), format!("{}\n", sugomi::metrics::USAGE))
        );
    }
}

fn check(dir: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = std::iter::once("check")
        .chain(args.iter().copied())
        .map(String::from)
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::cli::run(&args, dir, false, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn a_module_over_its_budget_is_a_finding_of_sugomi_check() {
    let dir = app();
    std::fs::write(
        dir.path().join("sugomi.json"),
        r#"{ "metrics": { "budgets": [
            { "id": "core-is-stable", "modules": "src/core", "maxInstability": 0.4, "why": "the core is depended on" },
            { "id": "each-folder", "modules": "src", "depth": 1, "maxCe": 1, "level": "warn" },
            { "id": "util-is-a-leaf", "modules": "src/util", "maxCa": 5 },
            { "modules": "src/app/", "maxCa": 0, "maxCe": 1 }
        ] } }"#,
    )
    .unwrap();
    let (code, out, err) = check(dir.path(), &[]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert_eq!(
        out,
        "src/app has Ce 2, over its budget of 1 (budgets[3])\n\
         warning: src/app has Ce 2, over its budget of 1 (each-folder)\n\
         src/core has instability 0.50, over its budget of 0.4 (core-is-stable)\n\
         \x20 why: the core is depended on\n\
         \nerrors: 2, warnings: 1\n"
    );
    // The baseline accepts them as any other finding.
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = ["baseline".to_string()];
    assert_eq!(
        sugomi::cli::run(&args, dir.path(), false, &mut out, &mut err),
        0
    );
    let (code, out, _) = check(dir.path(), &[]);
    assert_eq!(
        (code, out.as_str()),
        (0, "No findings.\naccepted by sugomi.baseline.json: 3\n")
    );
}

#[test]
fn a_budget_that_cannot_be_read_is_an_error() {
    for (config, error) in [
        (
            r#"{ "metrics": { "budgets": [{ "modules": "src", "maxInstability": 1.5 }] } }"#,
            "budgets[0]: maxInstability is from 0 to 1: 1.5",
        ),
        (
            r#"{ "metrics": { "budgets": [{ "modules": "src" }] } }"#,
            "budgets[0]: it sets no maximum: give maxCa, maxCe or maxInstability",
        ),
        (
            r#"{ "metrics": { "budgets": [{ "id": "x", "modules": "src", "maxCa": 1 }, { "id": "x", "modules": "a", "maxCa": 1 }] } }"#,
            "the id `x` names two budgets",
        ),
        (
            r#"{ "metrics": { "budget": [] } }"#,
            "unknown field `budget`",
        ),
    ] {
        let dir = app();
        std::fs::write(dir.path().join("sugomi.json"), config).unwrap();
        let (code, out, err) = check(dir.path(), &[]);
        assert_eq!((code, out.as_str()), (2, ""), "{config}");
        assert!(err.contains("invalid sugomi.json: metrics: "), "{err}");
        assert!(err.contains(error), "{config}: {err}");
    }
}

fn sugomi(dir: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::cli::run(&args, dir, false, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn a_budget_is_a_rule_explain_and_the_agent_guide_show_and_that_governs_its_modules() {
    let dir = app();
    std::fs::write(
        dir.path().join("sugomi.json"),
        r#"{ "decisions": [{ "id": "ADR-1", "title": "A stable core" }],
             "governance": "closed",
             "metrics": { "budgets": [
                 { "id": "core-is-stable", "modules": "src", "maxInstability": 0.4, "decision": "ADR-1" }
             ] } }"#,
    )
    .unwrap();
    let (_, out, _) = sugomi(dir.path(), &["explain", "core-is-stable"]);
    assert!(
        out.starts_with("core-is-stable (metrics budget), error\n"),
        "{out}"
    );
    assert!(out.contains("  governs: src\n"), "{out}");
    let (_, out, _) = sugomi(dir.path(), &["agent-guide"]);
    assert!(
        out.contains("\n## metrics\n\n### core-is-stable\n\nerror budget, on src\n"),
        "{out}"
    );
    // Only index.js, outside src, is governed by no rule.
    let (_, out, _) = check(dir.path(), &["--summary"]);
    assert!(out.starts_with("    1  governance\n"), "{out}");

    std::fs::write(
        dir.path().join("sugomi.json"),
        r#"{ "metrics": { "budgets": [{ "id": "b", "modules": "src", "maxCa": 1, "decision": "ADR-9" }] } }"#,
    )
    .unwrap();
    assert_eq!(
        check(dir.path(), &[]).2,
        "error: invalid sugomi.json: the rule `b` keeps the decision `ADR-9`, which decisions \
         does not declare\n"
    );
}

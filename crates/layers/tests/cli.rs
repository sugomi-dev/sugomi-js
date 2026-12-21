//! `sugomi layers`: the imports that go against the layers of `sugomi.json`.

use std::path::Path;

/// A project with `layers` as the `layers` section of its `sugomi.json`, and `files`.
fn project(layers: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let config = format!(r#"{{ "layers": {layers} }}"#);
    write(dir.path(), "sugomi.json", &config);
    for (path, text) in files {
        write(dir.path(), path, text);
    }
    dir
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The exit code, standard output and standard error of `sugomi layers <args>` in `root`.
fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = layers::cli::run(&args, root, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// What `sugomi layers` prints in `root`, when it finds forbidden imports.
fn forbidden(root: &Path) -> String {
    let (code, out, err) = run(root, &[]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    out
}

/// Asserts that `sugomi layers` finds nothing in `root`.
fn clean(root: &Path) {
    assert_eq!(
        run(root, &[]),
        (0, "No forbidden imports.\n".into(), String::new())
    );
}

const THREE: &str = r#"{ "order": ["controller", "service", "domain"] }"#;

#[test]
fn a_layer_imports_the_layers_below_it_and_never_one_above() {
    let dir = project(
        THREE,
        &[
            (
                "controller/user.js",
                "require('../service/user');\nrequire('../domain/user');",
            ),
            ("service/user.js", "require('../domain/user');"),
            (
                "domain/user.js",
                "// a rule\nconst user = require('../service/user');",
            ),
            (
                "domain/email.js",
                "require('../controller/user');\nrequire('./user');",
            ),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "domain/email.js:1 imports controller/user.js: domain is below controller in layers.order\n\
         domain/user.js:2 imports service/user.js: domain is below service in layers.order\n\
         \n2 forbidden imports\n"
    );
}

#[test]
fn a_project_whose_imports_follow_its_layers_is_clean() {
    let dir = project(
        THREE,
        &[
            ("controller/user.js", "require('../service/user');"),
            ("service/user.js", "require('../domain/user');"),
            ("domain/user.js", ""),
        ],
    );
    clean(dir.path());
}

#[test]
fn layers_side_by_side_import_each_other_and_the_ones_below() {
    let dir = project(
        r#"{ "order": [["controller", "queue"], "service"] }"#,
        &[
            ("controller/a.js", "require('../queue/b');"),
            (
                "queue/b.js",
                "require('../controller/a');\nrequire('../service/c');",
            ),
            ("service/c.js", "require('../queue/b');"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "service/c.js:1 imports queue/b.js: service is below queue in layers.order\n\
         \n1 forbidden import\n"
    );
}

#[test]
fn a_file_is_in_the_most_specific_layer_that_holds_it() {
    let dir = project(
        r#"{ "order": ["queue/consumers", "service", "queue"] }"#,
        &[
            ("queue/consumers/paid.js", "require('../../service/pay');"),
            ("queue/publish.js", "require('../service/pay');"),
            ("service/pay.js", "require('../queue/publish');"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "queue/publish.js:1 imports service/pay.js: queue is below service in layers.order\n\
         \n1 forbidden import\n"
    );
}

#[test]
fn a_file_in_no_layer_is_not_checked() {
    let dir = project(
        THREE,
        &[
            ("lib/a.js", "require('../controller/b');"),
            ("controller/b.js", "require('../lib/a');"),
            ("domain/c.js", ""),
            ("service/d.js", ""),
        ],
    );
    clean(dir.path());
}

#[test]
fn imports_of_types_only_are_checked_too() {
    let dir = project(
        THREE,
        &[
            ("domain/a.ts", "import type { B } from '../service/b';"),
            (
                "domain/c.js",
                "/** @param {import('../service/b').B} b */\nfunction c(b) {}",
            ),
            ("service/b.ts", "export type B = 1;"),
            ("controller/d.js", ""),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "domain/a.ts:1 imports service/b.ts: domain is below service in layers.order\n\
         domain/c.js:1 imports service/b.ts: domain is below service in layers.order\n\
         \n2 forbidden imports\n"
    );
}

#[test]
fn a_forbidden_import_the_order_allows_says_its_reason_unless_the_file_is_an_exception() {
    let dir = project(
        r#"{
            "order": ["controller", "service", "repository", "domain", "utils"],
            "forbid": [
                { "from": "controller", "to": "repository", "reason": "a controller goes through a service" },
                {
                    "from": "domain",
                    "to": ["utils/logger.js", "service"],
                    "except": ["domain/transition.js"],
                    "reason": "the domain does not log"
                },
                { "from": "**", "to": "**/__tests__/**", "except": ["**/__tests__/**"], "reason": "tests stay in __tests__" }
            ]
        }"#,
        &[
            (
                "controller/a.js",
                "require('../service/b');\nrequire('../repository/c');",
            ),
            (
                "service/b.js",
                "require('../repository/c');\nrequire('./__tests__/helper');",
            ),
            ("service/__tests__/helper.js", ""),
            ("service/__tests__/b.test.js", "require('./helper');"),
            ("repository/c.js", "require('../domain/d');"),
            (
                "domain/d.js",
                "require('../utils/logger');\nrequire('../utils/date');",
            ),
            ("domain/transition.js", "require('../utils/logger');"),
            ("utils/logger.js", ""),
            ("utils/date.js", ""),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "controller/a.js:2 imports repository/c.js: a controller goes through a service\n\
         domain/d.js:1 imports utils/logger.js: the domain does not log\n\
         service/b.js:2 imports service/__tests__/helper.js: tests stay in __tests__\n\
         \n3 forbidden imports\n"
    );
}

#[test]
fn a_rule_says_its_reason_also_for_an_import_the_order_forbids() {
    let dir = project(
        r#"{
            "order": ["service", "domain"],
            "forbid": [{ "from": "domain", "to": "service", "reason": "the domain has no I/O" }]
        }"#,
        &[
            ("domain/a.js", "require('../service/b');"),
            ("service/b.js", ""),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "domain/a.js:1 imports service/b.js: the domain has no I/O\n\n1 forbidden import\n"
    );
}

#[test]
fn ignored_files_are_neither_checked_nor_imported() {
    let dir = project(
        r#"{ "order": ["service", "domain"], "ignore": ["**/__mocks__/**"] }"#,
        &[
            ("domain/__mocks__/a.js", "require('../../service/b');"),
            ("domain/c.js", "require('../service/__mocks__/d');"),
            ("service/__mocks__/d.js", ""),
            ("service/b.js", ""),
        ],
    );
    clean(dir.path());
}

#[test]
fn json_lists_the_forbidden_imports() {
    let dir = project(
        THREE,
        &[
            ("domain/a.js", "\nrequire('../service/b');"),
            ("service/b.js", ""),
            ("controller/c.js", ""),
        ],
    );
    let (code, out, err) = run(dir.path(), &["--json"]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&out).unwrap(),
        serde_json::json!({ "forbidden": [{
            "file": "domain/a.js",
            "line": 2,
            "imports": "service/b.js",
            "reason": "domain is below service in layers.order"
        }] })
    );
    let dir = project(
        THREE,
        &[
            ("domain/a.js", ""),
            ("service/b.js", ""),
            ("controller/c.js", ""),
        ],
    );
    assert_eq!(
        run(dir.path(), &["--json"]),
        (0, "{\"forbidden\":[]}\n".into(), String::new())
    );
}

#[test]
fn github_annotates_the_line_of_each_forbidden_import() {
    let dir = project(
        r#"{ "order": ["service", "domain"], "forbid": [{ "from": "domain", "to": "service", "reason": "no I/O: 100%, really" }] }"#,
        &[
            ("domain/a.js", "require('../service/b');"),
            ("service/b.js", ""),
        ],
    );
    let (code, out, err) = run(dir.path(), &["--github"]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert_eq!(
        out,
        "::error file=domain/a.js,line=1,title=layers::domain/a.js imports service/b.js: no I/O: 100%25, really\n"
    );
}

#[test]
fn a_layer_of_the_order_that_holds_no_source_is_an_error() {
    let dir = project(
        r#"{ "order": ["controller", ["servce", "queue"]] }"#,
        &[("controller/a.js", ""), ("queue/b.js", "")],
    );
    assert_eq!(
        run(dir.path(), &[]),
        (
            2,
            String::new(),
            "error: layers.order: servce holds no source file\n".into()
        )
    );
}

#[test]
fn a_config_error_says_what_is_wrong() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = run(dir.path(), &[]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert_eq!(
        err,
        format!(
            "error: {} not found\n",
            dir.path().join("sugomi.json").display()
        )
    );
    write(dir.path(), "sugomi.json", r#"{ "dead": {} }"#);
    assert_eq!(
        run(dir.path(), &[]).2,
        "error: sugomi.json has no `layers` section\n"
    );
    for (layers, error) in [
        (
            r#"{ "order": ["a"], "orders": [] }"#,
            "unknown field `orders`",
        ),
        (
            r#"{ "order": ["a"], "forbid": [{ "from": "a", "to": "b" }] }"#,
            "missing field `reason`",
        ),
        (r#"{ "order": [1] }"#, "data did not match any variant"),
        (r#"{ "order": ["a["] }"#, "invalid glob `a[`"),
        (r#"{ "order": ["a"], "ignore": ["{"] }"#, "invalid glob `{`"),
        (
            r#"{ "order": ["a"], "forbid": [{ "from": "a", "to": "b[", "reason": "r" }] }"#,
            "invalid glob `b[`",
        ),
    ] {
        let dir = project(layers, &[("a/b.js", "")]);
        let (code, _, err) = run(dir.path(), &[]);
        assert_eq!(code, 2, "{layers}");
        assert!(
            err.starts_with("error: invalid sugomi.json: layers: "),
            "{err}"
        );
        assert!(err.contains(error), "{layers}: {err}");
    }
}

#[test]
fn help_says_how_the_layers_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = run(dir.path(), &["--help"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("\"order\""), "{out}");
    assert!(out.ends_with(&format!("{}\n", layers::cli::USAGE)), "{out}");
}

#[test]
fn an_unknown_argument_is_a_usage_error() {
    let dir = project(THREE, &[]);
    for args in [&["--nope"][..], &["--json", "--github"], &["x"]] {
        assert_eq!(
            run(dir.path(), args),
            (2, String::new(), format!("{}\n", layers::cli::USAGE)),
            "{args:?}"
        );
    }
}

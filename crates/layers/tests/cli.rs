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

/// What `sugomi layers` prints in `root`, when it finds errors.
fn forbidden(root: &Path) -> String {
    let (code, out, err) = run(root, &[]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    out
}

/// Asserts that `sugomi layers` finds nothing in `root`.
fn clean(root: &Path) {
    assert_eq!(run(root, &[]), (0, "No findings.\n".into(), String::new()));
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
        "domain/email.js:1 imports controller/user.js, above it: domain is below controller in \
         layers.order (order)\n\
         domain/user.js:2 imports service/user.js, above it: domain is below service in \
         layers.order (order)\n\
         \nerrors: 2, warnings: 0\n"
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
        "service/c.js:1 imports queue/b.js, above it: service is below queue in layers.order \
         (order)\n\nerrors: 1, warnings: 0\n"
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
        "queue/publish.js:1 imports service/pay.js, above it: queue is below service in \
         layers.order (order)\n\nerrors: 1, warnings: 0\n"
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
        "domain/a.ts:1 imports service/b.ts, above it: domain is below service in layers.order \
         (order)\n\
         domain/c.js:1 imports service/b.ts, above it: domain is below service in layers.order \
         (order)\n\
         \nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn a_forbidden_import_the_order_allows_says_why_unless_a_file_is_an_exception() {
    let dir = project(
        r#"{
            "order": ["controller", "service", "repository", "domain", "utils"],
            "forbid": [
                { "id": "via-service", "from": "controller", "to": "repository", "why": "a controller goes through a service" },
                {
                    "from": "domain",
                    "to": ["utils", "service"],
                    "exceptFrom": ["domain/transition.js"],
                    "exceptTo": ["utils/date.js"],
                    "why": "the domain does not log"
                },
                { "from": "**", "to": "**/__tests__/**", "exceptFrom": ["**/__tests__/**"] }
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
        "controller/a.js:2 imports repository/c.js (via-service)\n\
         \x20 why: a controller goes through a service\n\
         domain/d.js:1 imports utils/logger.js (forbid[1])\n  why: the domain does not log\n\
         service/b.js:2 imports service/__tests__/helper.js (forbid[2])\n\
         \nerrors: 3, warnings: 0\n"
    );
}

#[test]
fn a_rule_says_why_also_for_an_import_the_order_forbids() {
    let dir = project(
        r#"{
            "order": ["service", "domain"],
            "forbid": [{ "from": "domain", "to": "service", "why": "the domain has no I/O" }]
        }"#,
        &[
            ("domain/a.js", "require('../service/b');"),
            ("service/b.js", ""),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "domain/a.js:1 imports service/b.js (forbid[0])\n  why: the domain has no I/O\n\
         \nerrors: 1, warnings: 0\n"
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
fn json_lists_the_findings() {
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
        serde_json::json!({ "findings": [{
            "rule": "order",
            "level": "error",
            "file": "domain/a.js",
            "line": 2,
            "message": "imports service/b.js, above it: domain is below service in layers.order"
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
        (0, "{\"findings\":[]}\n".into(), String::new())
    );
}

#[test]
fn github_annotates_the_line_of_each_finding() {
    let dir = project(
        r#"{ "order": ["service", "domain"], "forbid": [{ "id": "pure", "from": "domain", "to": "service", "why": "no I/O: 100%, really" }] }"#,
        &[
            ("domain/a.js", "require('../service/b');"),
            ("service/b.js", ""),
        ],
    );
    let (code, out, err) = run(dir.path(), &["--github"]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert_eq!(
        out,
        "::error file=domain/a.js,line=1,title=pure::imports service/b.js: no I/O: 100%25, really\n"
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
            r#"{ "order": ["a"], "forbid": [{ "to": "b" }] }"#,
            "missing field `from`",
        ),
        (
            r#"{ "order": ["a"], "forbid": [{ "from": "a", "reason": "r" }] }"#,
            "unknown field `reason`",
        ),
        (
            r#"{ "forbid": [{ "id": "x", "from": "a" }], "cycles": [{ "id": "x", "roots": "a" }] }"#,
            "the id `x` names two rules",
        ),
        (
            r#"{ "allow": [{ "from": "a", "packages": ["b["] }] }"#,
            "invalid glob `b[`",
        ),
        (r#"{ "allow": [{ "from": "a[" }] }"#, "invalid glob `a[`"),
        (
            r#"{ "reaching": [{ "from": "a", "to": "a[" }] }"#,
            "invalid glob `a[`",
        ),
        (r#"{ "cycles": [{ "roots": "a[" }] }"#, "invalid glob `a[`"),
        (
            r#"{ "forbid": [{ "from": "a", "level": "loud" }] }"#,
            "unknown variant `loud`",
        ),
        (r#"{ "order": [1] }"#, "data did not match any variant"),
        (r#"{ "order": ["a["] }"#, "invalid glob `a[`"),
        (r#"{ "order": ["a"], "ignore": ["{"] }"#, "invalid glob `{`"),
        (
            r#"{ "order": ["a"], "forbid": [{ "from": "a", "to": "b[" }] }"#,
            "invalid glob `b[`",
        ),
        (
            r#"{ "tags": { "a": ["t"] }, "tagRules": [{ "id": "x", "tag": "u", "onlyTags": ["t"] }] }"#,
            "x: no path of tags gives the tag `u`",
        ),
        (
            r#"{ "tags": { "a": ["t"] }, "tagRules": [{ "id": "x", "tag": "t", "notTags": ["v"] }] }"#,
            "x: no path of tags gives the tag `v`",
        ),
        (r#"{ "tags": { "a[": ["t"] } }"#, "invalid glob `a[`"),
        (r#"{ "owners": { "shared": ["a["] } }"#, "invalid glob `a[`"),
        (
            r#"{ "publicApi": [{ "id": "x", "modules": "a/**", "entry": ["index.ts"] }] }"#,
            "x: `a/**` holds no one folder: a module is a folder, and `**` goes any depth",
        ),
        (
            r#"{ "publicApi": [{ "modules": "a", "entry": ["b["] }] }"#,
            "invalid glob `b[`",
        ),
        (
            r#"{ "forbid": [{ "id": "x", "from": "a/<f>", "to": "b/<g>" }] }"#,
            "x: `<g>` in `b/<g>` is captured by no path of from",
        ),
        (
            r#"{ "forbid": [{ "id": "x", "from": "a/**/<f>", "to": "b" }] }"#,
            "x: `<f>` in `a/**/<f>` comes after `**`, so it has no place to capture",
        ),
        (
            r#"{ "forbid": [{ "id": "x", "from": "a/x<f>", "to": "b" }] }"#,
            "x: `a/x<f>` captures part of a folder; a capture is a whole folder or file",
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
    assert!(
        out.ends_with(&format!("{}\n", layers::cli::usage())),
        "{out}"
    );
}

#[test]
fn an_unknown_argument_is_a_usage_error() {
    let dir = project(THREE, &[]);
    for args in [
        &["--nope"][..],
        &["--json", "--github"],
        &["x"],
        &["--level"],
    ] {
        assert_eq!(
            run(dir.path(), args),
            (2, String::new(), format!("{}\n", layers::cli::usage())),
            "{args:?}"
        );
    }
}

#[test]
fn packages_and_builtins_are_forbidden_by_name() {
    let dir = project(
        r#"{
            "forbid": [
                { "id": "pure", "from": "domain", "packages": ["axios", "fs", "@aws-sdk/*"], "exceptFrom": ["domain/http.js"] },
                { "id": "runtime", "from": "service", "packages": ["zod"], "includeTypeOnly": false }
            ]
        }"#,
        &[
            (
                "domain/a.ts",
                "import axios from 'axios/lib/core';\nimport { readFile } from 'node:fs';\n\
                 import { S3 } from '@aws-sdk/client-s3';\nimport x from 'axios-retry';",
            ),
            ("domain/http.js", "require('axios');"),
            ("service/b.ts", "import type { Z } from 'zod';"),
            ("service/c.ts", "import { z } from 'zod';"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "domain/a.ts:1 imports axios (pure)\n\
         domain/a.ts:2 imports node:fs (pure)\n\
         domain/a.ts:3 imports @aws-sdk/client-s3 (pure)\n\
         service/c.ts:1 imports zod (runtime)\n\
         \nerrors: 4, warnings: 0\n"
    );
}

#[test]
fn an_import_of_types_only_counts_but_where_a_rule_says_otherwise() {
    let dir = project(
        r#"{ "forbid": [{ "id": "values", "from": "domain", "to": "service", "includeTypeOnly": false }] }"#,
        &[
            ("domain/a.ts", "import type { B } from '../service/b';"),
            ("domain/c.ts", "import { b } from '../service/b';"),
            ("service/b.ts", "export const b = 1;"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "domain/c.ts:1 imports service/b.ts (values)\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn allow_lets_in_only_its_files_and_packages() {
    let dir = project(
        r#"{
            "allow": [
                { "id": "utils-alone", "from": "utils", "only": [], "packages": ["dayjs"], "why": "utils stand alone" },
                { "id": "ui", "from": "ui", "only": ["utils", "ui-kit"], "exceptFrom": ["ui/legacy.js"], "includeTypeOnly": false },
                { "id": "off", "from": "**", "only": [], "level": "off" }
            ],
            "ignore": ["**/__mocks__/**"]
        }"#,
        &[
            (
                "utils/date.js",
                "require('dayjs/plugin/utc');\nrequire('./format');\nrequire('lodash');\nrequire('../ui/button');\nrequire('./__mocks__/x');",
            ),
            ("utils/format.js", ""),
            ("utils/__mocks__/x.js", ""),
            (
                "ui/button.ts",
                "import '../utils/date';\nimport '../ui-kit/b';\nimport 'react';\nimport '../service/s';",
            ),
            ("ui/kinds.ts", "import type { S } from '../service/s';"),
            ("ui/legacy.js", "require('../service/s');"),
            ("ui-kit/b.js", ""),
            ("service/s.ts", "export type S = 1;"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "ui/button.ts:4 imports service/s.ts, which allow.only leaves out (ui)\n\
         utils/date.js:3 imports lodash, which allow.packages leaves out (utils-alone)\n\
         \x20 why: utils stand alone\n\
         utils/date.js:4 imports ui/button.ts, which allow.only leaves out (utils-alone)\n\
         \nerrors: 3, warnings: 0\n"
    );
}

#[test]
fn reaching_follows_the_chain_but_leaves_direct_imports_to_forbid() {
    let dir = project(
        r#"{
            "reaching": [
                { "id": "ui-not-db", "from": "ui", "to": "db", "exceptTo": ["db/types.js"], "exceptFrom": ["ui/admin.js"] },
                { "id": "values", "from": "ui", "to": "db", "includeTypeOnly": false, "level": "warn" }
            ]
        }"#,
        &[
            ("ui/button.ts", "import '../orders/cart';"),
            ("ui/admin.js", "require('../orders/cart');"),
            ("ui/types.ts", "import type { T } from '../orders/types';"),
            (
                "orders/cart.js",
                "require('../db/client');\nrequire('../db/types');",
            ),
            ("orders/types.ts", "import type { C } from '../db/client';"),
            ("db/client.js", ""),
            ("db/types.js", ""),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "warning: ui/admin.js:1 reaches db/client.js: ui/admin.js → orders/cart.js → \
         db/client.js (values)\n\
         warning: ui/admin.js:1 reaches db/types.js: ui/admin.js → orders/cart.js → \
         db/types.js (values)\n\
         ui/button.ts:1 reaches db/client.js: ui/button.ts → orders/cart.js → db/client.js \
         (ui-not-db)\n\
         warning: ui/button.ts:1 reaches db/client.js: ui/button.ts → orders/cart.js → \
         db/client.js (values)\n\
         warning: ui/button.ts:1 reaches db/types.js: ui/button.ts → orders/cart.js → \
         db/types.js (values)\n\
         ui/types.ts:1 reaches db/client.js: ui/types.ts → orders/types.ts → db/client.js \
         (ui-not-db)\n\
         \nerrors: 2, warnings: 4\n"
    );
}

#[test]
fn reaching_stops_at_the_first_file_it_forbids_and_goes_through_the_ones_it_tolerates() {
    // An app reaching another app: within one app every file is forbidden ground, so the
    // chains inside it are direct imports of forbidden files, never reported here.
    let dir = project(
        r#"{ "reaching": [{ "id": "apart", "from": "apps/*/src/**", "to": "apps/*/src/**", "exceptTo": ["apps/web"] }] }"#,
        &[
            ("apps/a/src/x.ts", "import './y';"),
            ("apps/a/src/y.ts", "import './z';"),
            ("apps/a/src/z.ts", ""),
            ("apps/a/src/p.ts", "import '../../../packages/q';"),
            ("packages/q.ts", "import '../apps/b/src/r';"),
            ("apps/b/src/r.ts", "import './deeper';"),
            ("apps/b/src/deeper.ts", ""),
            ("apps/a/src/s.ts", "import '../../b/src/t';"),
            ("apps/b/src/t.ts", "import './r';"),
            ("apps/a/src/e.ts", "import '../../web/src/w';"),
            ("apps/web/src/w.ts", "import '../../b/src/r';"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "apps/a/src/e.ts:1 reaches apps/b/src/r.ts: apps/a/src/e.ts → apps/web/src/w.ts → \
         apps/b/src/r.ts (apart)\n\
         apps/a/src/p.ts:1 reaches apps/b/src/r.ts: apps/a/src/p.ts → packages/q.ts → \
         apps/b/src/r.ts (apart)\n\
         \nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn every_file_of_an_import_loop_is_reported_with_its_shortest_loop() {
    let dir = project(
        r#"{ "cycles": [
            { "id": "no-loops", "roots": "src", "decision": "ADR-1" },
            { "id": "values", "roots": "src", "includeTypeOnly": false, "level": "off" }
        ] }"#,
        &[
            ("sugomi.json", ""),
            ("src/a.js", "require('./b');\nrequire('./c');"),
            ("src/b.js", "require('./a');"),
            ("src/c.js", "require('./d');"),
            ("src/d.js", "require('./a');"),
            ("src/self.js", "require('./self');"),
            ("lib/x.js", "require('./y');"),
            ("lib/y.js", "require('./x');"),
        ],
    );
    write(
        dir.path(),
        "sugomi.json",
        r#"{
            "decisions": [{ "id": "ADR-1", "title": "No loops" }],
            "layers": { "cycles": [{ "id": "no-loops", "roots": "src", "decision": "ADR-1" }] }
        }"#,
    );
    assert_eq!(
        forbidden(dir.path()),
        "src/a.js:1 sits on an import loop: src/a.js → src/b.js → src/a.js (no-loops, ADR-1)\n\
         src/b.js:1 sits on an import loop: src/b.js → src/a.js → src/b.js (no-loops, ADR-1)\n\
         src/c.js:1 sits on an import loop: src/c.js → src/d.js → src/a.js → src/c.js \
         (no-loops, ADR-1)\n\
         src/d.js:1 sits on an import loop: src/d.js → src/a.js → src/c.js → src/d.js \
         (no-loops, ADR-1)\n\
         \nerrors: 4, warnings: 0\n"
    );
}

#[test]
fn a_loop_longer_than_twelve_files_is_not_followed() {
    let files: Vec<(String, String)> = (0..13)
        .map(|i| {
            (
                format!("src/f{i}.js"),
                format!("require('./f{}');", (i + 1) % 13),
            )
        })
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let dir = project(r#"{ "cycles": [{ "roots": "src" }] }"#, &files);
    clean(dir.path());
}

#[test]
fn a_rule_may_only_keep_a_declared_decision() {
    let dir = project(
        r#"{ "forbid": [{ "id": "pure", "from": "a", "decision": "ADR-9" }] }"#,
        &[("a/b.js", "")],
    );
    assert_eq!(
        run(dir.path(), &[]).2,
        "error: invalid sugomi.json: the rule `pure` keeps the decision `ADR-9`, which decisions \
         does not declare\n"
    );
}

#[test]
fn warnings_are_shown_without_failing_and_rules_off_are_not_checked() {
    let dir = project(
        r#"{ "forbid": [
            { "id": "soon", "from": "domain", "to": "service", "level": "warn" },
            { "id": "never", "from": "domain", "to": "service", "level": "off" }
        ] }"#,
        &[
            ("domain/a.js", "require('../service/b');"),
            ("service/b.js", ""),
        ],
    );
    assert_eq!(
        run(dir.path(), &[]),
        (
            0,
            "warning: domain/a.js:1 imports service/b.js (soon)\n\nerrors: 0, warnings: 1\n".into(),
            String::new()
        )
    );
}

#[test]
fn filters_narrow_the_report_and_a_bad_ref_is_an_error() {
    let dir = project(
        THREE,
        &[
            ("domain/a.js", "require('../service/b');"),
            ("domain/c.js", "require('../service/b');"),
            ("service/b.js", ""),
            ("controller/d.js", ""),
        ],
    );
    let (code, out, _) = run(dir.path(), &["--paths", "domain/c.js", "--summary"]);
    assert_eq!(
        (code, out.as_str()),
        (1, "    1  order\n\nerrors: 1, warnings: 0\n")
    );
    let (code, _, err) = run(dir.path(), &["--since", "main"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: "), "{err}");
}

#[test]
fn a_rule_may_see_only_the_files_that_open_with_a_directive() {
    let dir = project(
        r#"{
            "forbid": [
                { "id": "client-no-db", "from": "app", "to": "db", "whenDeclaring": ["use client"] },
                { "id": "server-no-dom", "from": "app", "packages": ["react-dom"],
                  "whenNotDeclaring": ["use client"] }
            ],
            "allow": [
                { "id": "client-only-ui", "from": "app", "only": ["ui", "db"], "whenDeclaring": ["use client"] }
            ],
            "reaching": [
                { "id": "client-never-reaches-db", "from": "app", "to": "db", "whenDeclaring": ["use client"] }
            ]
        }"#,
        &[
            (
                "app/client.tsx",
                "'use client';\nimport '../db/pool';\nimport 'react-dom';",
            ),
            (
                "app/server.tsx",
                "import '../db/pool';\nimport 'react-dom';\nimport '../lib/x';",
            ),
            ("lib/x.ts", "import '../db/pool';"),
            ("app/widget.tsx", "\"use client\";\nimport '../lib/x';"),
            ("db/pool.ts", ""),
            (
                "package.json",
                r#"{ "dependencies": { "react-dom": "1" } }"#,
            ),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "app/client.tsx:2 imports db/pool.ts (client-no-db)\n\
         app/server.tsx:2 imports react-dom (server-no-dom)\n\
         app/widget.tsx:2 reaches db/pool.ts: app/widget.tsx → lib/x.ts → db/pool.ts \
         (client-never-reaches-db)\n\
         app/widget.tsx:2 imports lib/x.ts, which allow.only leaves out (client-only-ui)\n\
         \nerrors: 4, warnings: 0\n"
    );
}

#[test]
fn a_capture_of_from_says_which_folder_to_and_except_to_mean() {
    let dir = project(
        r#"{
            "forbid": [
                { "id": "features-are-islands", "from": "src/features/<f>", "to": "src/features",
                  "exceptTo": ["src/features/<f>", "src/features/shared"] },
                { "id": "own-tests", "from": "src/<area>/<f>/**", "to": "test/<area>/**",
                  "exceptTo": ["test/<area>/<f>/**"] }
            ],
            "allow": [
                { "id": "apps-are-islands", "from": "apps/<app>", "only": ["apps/<app>", "libs"] }
            ],
            "reaching": [
                { "id": "no-reaching-another-app", "from": "apps/<app>", "to": "apps",
                  "exceptTo": ["apps/<app>"] }
            ]
        }"#,
        &[
            (
                "src/features/cart/a.ts",
                "import './b';\nimport '../checkout/c';\nimport '../shared/s';\nimport '../../../test/features/cart/a.test';\nimport '../../../test/features/checkout/c.test';",
            ),
            ("src/features/cart/b.ts", ""),
            ("src/features/checkout/c.ts", "import '../cart/b';"),
            ("src/features/shared/s.ts", ""),
            ("test/features/cart/a.test.ts", ""),
            ("test/features/checkout/c.test.ts", ""),
            (
                "apps/web/main.ts",
                "import './page';\nimport '../../libs/ui';\nimport '../../libs/bridge';",
            ),
            ("apps/web/page.ts", ""),
            ("apps/api/main.ts", "import '../web/page';"),
            ("libs/ui.ts", ""),
            ("libs/bridge.ts", "import '../apps/api/main';"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "apps/api/main.ts:1 imports apps/web/page.ts, which allow.only leaves out (apps-are-islands)\n\
         apps/web/main.ts:3 reaches apps/api/main.ts: apps/web/main.ts → libs/bridge.ts → apps/api/main.ts (no-reaching-another-app)\n\
         src/features/cart/a.ts:2 imports src/features/checkout/c.ts (features-are-islands)\n\
         src/features/cart/a.ts:5 imports test/features/checkout/c.test.ts (own-tests)\n\
         src/features/checkout/c.ts:1 imports src/features/cart/b.ts (features-are-islands)\n\
         \nerrors: 5, warnings: 0\n"
    );
}

#[test]
fn via_only_and_via_not_say_which_files_a_reported_loop_may_pass_through() {
    let dir = project(
        r#"{ "cycles": [
            { "id": "through-the-barrel", "roots": "src", "viaOnly": ["src/index.js", "src/a.js", "src/b.js"] },
            { "id": "not-through-generated", "roots": "src", "viaNot": ["src/gen"] }
        ] }"#,
        &[
            ("src/index.js", "require('./a');"),
            ("src/a.js", "require('./index');\nrequire('./gen/g');"),
            ("src/b.js", "require('./c');"),
            ("src/c.js", "require('./b');"),
            ("src/gen/g.js", "require('../a');"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "src/a.js:1 sits on an import loop: src/a.js → src/index.js → src/a.js (not-through-generated)\n\
         src/a.js:1 sits on an import loop: src/a.js → src/index.js → src/a.js (through-the-barrel)\n\
         src/b.js:1 sits on an import loop: src/b.js → src/c.js → src/b.js (not-through-generated)\n\
         src/c.js:1 sits on an import loop: src/c.js → src/b.js → src/c.js (not-through-generated)\n\
         src/index.js:1 sits on an import loop: src/index.js → src/a.js → src/index.js (not-through-generated)\n\
         src/index.js:1 sits on an import loop: src/index.js → src/a.js → src/index.js (through-the-barrel)\n\
         \nerrors: 6, warnings: 0\n"
    );
}

#[test]
fn a_forbid_rule_may_count_only_dynamic_or_only_static_imports_or_those_that_resolve_to_nothing() {
    let dir = project(
        r#"{ "forbid": [
            { "id": "pages-load-lazily", "from": "src", "to": "src/pages", "dynamic": false },
            { "id": "the-domain-loads-nothing-lazily", "from": "src/domain", "to": "src", "packages": ["*"], "dynamic": true },
            { "id": "imports-resolve", "from": "src", "unresolvable": true },
            { "id": "no-builtins-in-ui", "from": "src/ui", "packages": ["node:*"] }
        ] }"#,
        &[
            (
                "src/app.ts",
                "import './pages/home';\nconst about = import('./pages/about');\nimport './missing';",
            ),
            ("src/pages/home.ts", ""),
            ("src/pages/about.ts", ""),
            (
                "src/domain/d.ts",
                "import '../util';\nconst u = import('../lazy');\nconst l = import('lodash');",
            ),
            ("src/util.ts", ""),
            ("src/lazy.ts", ""),
            (
                "src/ui/button.ts",
                "import fs from 'fs';\nimport path from 'node:path';\nimport x from 'axios';",
            ),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "src/app.ts:1 imports src/pages/home.ts (pages-load-lazily)\n\
         src/app.ts:3 imports ./missing, which resolves to no file (imports-resolve)\n\
         src/domain/d.ts:2 imports src/lazy.ts (the-domain-loads-nothing-lazily)\n\
         src/domain/d.ts:3 imports lodash (the-domain-loads-nothing-lazily)\n\
         src/ui/button.ts:1 imports node:fs (no-builtins-in-ui)\n\
         src/ui/button.ts:2 imports node:path (no-builtins-in-ui)\n\
         \nerrors: 6, warnings: 0\n"
    );
}

#[test]
fn from_outside_a_module_only_its_entry_files_may_be_imported() {
    let dir = project(
        r#"{ "publicApi": [
            { "id": "features-have-a-public-api", "modules": "src/features/<f>", "entry": ["index.ts"] },
            { "id": "lib-api", "modules": "lib", "entry": ["index.ts", "public/**"], "includeTypeOnly": false }
        ] }"#,
        &[
            (
                "src/app.ts",
                "import './features/cart';\nimport './features/cart/internal';\n\
                 import '../lib/index';\nimport '../lib/public/a';\nimport '../lib/private';\n\
                 import type { T } from '../lib/types';",
            ),
            (
                "src/features/cart/index.ts",
                "import './internal';\nimport '../checkout/x';",
            ),
            ("src/features/cart/internal.ts", ""),
            ("src/features/checkout/index.ts", ""),
            ("src/features/checkout/x.ts", ""),
            ("lib/index.ts", ""),
            ("lib/public/a.ts", ""),
            ("lib/private.ts", ""),
            ("lib/types.ts", "export type T = 1;"),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "src/app.ts:2 imports src/features/cart/internal.ts, past the public API of \
         src/features/cart (index.ts) (features-have-a-public-api)\n\
         src/app.ts:5 imports lib/private.ts, past the public API of lib (index.ts, public/**) \
         (lib-api)\n\
         src/features/cart/index.ts:2 imports src/features/checkout/x.ts, past the public API of \
         src/features/checkout (index.ts) (features-have-a-public-api)\n\
         \nerrors: 3, warnings: 0\n"
    );
}

#[test]
fn a_tag_rule_says_what_the_files_of_a_tag_may_import_by_the_tags_of_the_imported_file() {
    let dir = project(
        r#"{
            "tags": {
                "src/shop": ["scope:shop"],
                "src/admin": ["scope:admin"],
                "src/ui": ["type:ui"],
                "src/shop/ui": ["type:ui"],
                "src/util": ["type:util"]
            },
            "tagRules": [
                { "id": "ui-is-low", "tag": "type:ui", "onlyTags": ["type:ui", "type:util"] },
                { "id": "shop-not-admin", "tag": "scope:shop", "notTags": ["scope:admin"] }
            ]
        }"#,
        &[
            (
                "src/ui/button.ts",
                "import '../util/x';\nimport '../shop/cart';\nimport '../legacy/y';",
            ),
            ("src/ui/icon.ts", "import './button';"),
            ("src/util/x.ts", ""),
            (
                "src/shop/cart.ts",
                "import '../admin/panel';\nimport '../ui/button';",
            ),
            ("src/shop/ui/list.ts", "import '../cart';"),
            ("src/admin/panel.ts", ""),
            ("src/legacy/y.ts", ""),
        ],
    );
    assert_eq!(
        forbidden(dir.path()),
        "src/shop/cart.ts:1 imports src/admin/panel.ts, tagged scope:admin: scope:shop may not \
         import scope:admin (shop-not-admin)\n\
         src/ui/button.ts:2 imports src/shop/cart.ts, tagged scope:shop: type:ui may import only \
         type:ui, type:util (ui-is-low)\n\
         src/ui/button.ts:3 imports src/legacy/y.ts, tagged nothing: type:ui may import only \
         type:ui, type:util (ui-is-low)\n\
         \nerrors: 3, warnings: 0\n"
    );
}

#[test]
fn a_file_importing_one_another_team_owns_in_codeowners_is_a_finding_unless_it_is_shared() {
    let dir = project(
        r#"{ "owners": { "id": "teams", "level": "warn", "shared": ["src/common"],
                         "why": "a team asks before it depends on another" } }"#,
        &[
            (
                ".github/CODEOWNERS",
                "# owners\n*  @org/core\n/src/billing/ @org/billing\nsrc/admin/** @org/admin\n\
                 shared/\ndocs/*.md @org/docs\n",
            ),
            (
                "src/billing/a.ts",
                "import '../admin/b';\nimport '../common/c';\nimport '../core/d';\n\
                 import '../../shared/e';\nimport './f';",
            ),
            ("src/billing/f.ts", ""),
            ("src/admin/b.ts", ""),
            ("src/common/c.ts", ""),
            ("src/core/d.ts", "import '../billing/f';"),
            ("shared/e.ts", "import '../src/admin/b';"),
        ],
    );
    let why = "  why: a team asks before it depends on another\n";
    assert_eq!(
        run(dir.path(), &[]),
        (
            0,
            format!(
                "warning: src/billing/a.ts:1 imports src/admin/b.ts, owned by @org/admin, from a \
                 file owned by @org/billing (teams)\n{why}\
                 warning: src/billing/a.ts:3 imports src/core/d.ts, owned by @org/core, from a \
                 file owned by @org/billing (teams)\n\
                 warning: src/core/d.ts:1 imports src/billing/f.ts, owned by @org/billing, from a \
                 file owned by @org/core (teams)\n\
                 \nerrors: 0, warnings: 3\n"
            ),
            String::new()
        )
    );
}

#[test]
fn owners_without_a_codeowners_file_is_an_error() {
    let dir = project(r#"{ "owners": {} }"#, &[("a/b.js", "")]);
    let (code, _, err) = run(dir.path(), &[]);
    assert_eq!(
        (code, err.as_str()),
        (
            2,
            "error: invalid sugomi.json: layers: owners: there is no CODEOWNERS in .github, \
             the root or docs\n"
        )
    );
}

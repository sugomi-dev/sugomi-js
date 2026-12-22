//! `sugomi doctor` and `sugomi explain`: whether the config means what its author thinks, whether
//! each rule bites, and what a rule or a decision is for.

use std::path::Path;

fn project(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in std::iter::once(&("sugomi.json", config)).chain(files) {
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
    ("controller/a.ts", "import '../service/b';"),
    ("service/b.ts", ""),
    ("domain/c.ts", ""),
    ("pkg/one/index.ts", ""),
];

#[test]
fn a_healthy_config_says_so() {
    let dir = project(
        r#"{
            "decisions": [{ "id": "ADR-1", "title": "Layers", "scope": ["domain"] }],
            "layers": { "order": ["controller", "service", "domain"],
                        "forbid": [{ "id": "pure", "from": "domain", "to": "service", "why": "pure", "decision": "ADR-1" }] }
        }"#,
        FILES,
    );
    assert_eq!(
        run(dir.path(), &["doctor"]),
        (0, "The config is healthy.\n".into(), String::new())
    );
    assert_eq!(run(dir.path(), &["doctor", "--strict"]).0, 0);
}

#[test]
fn doctor_reports_what_the_config_does_not_mean() {
    let dir = project(
        r#"{
            "decisions": [
                { "id": "ADR-1", "title": "Kept", "scope": ["nowhere/**"],
                  "alternatives": [{ "option": "x", "whyNot": "y", "refusedBy": "ghost" }, { "option": "z", "whyNot": "w" }],
                  "supersedes": "ADR-0" },
                { "id": "ADR-2", "title": "Kept by nothing" },
                { "id": "ADR-3", "title": "Unenforceable", "whyNotEnforceable": "taste" },
                { "id": "ADR-4", "title": "Not yet", "scope": ["domain"], "notYet": "later", "enforcement": "none" },
                { "id": "ADR-5", "title": "Planned", "scope": ["plugins/**"], "notYet": "soon", "supersedes": "ADR-1" },
                { "id": "ADR-6", "title": "Bad scope", "scope": ["a["], "enforcement": "none" }
            ],
            "layers": {
                "forbid": [
                    { "id": "ghost-from", "from": "nowhere", "to": "service", "exceptFrom": ["x"], "exceptTo": ["service"], "why": "w", "decision": "ADR-1" },
                    { "id": "fine", "from": "controller", "to": "domain" }
                ],
                "allow": [{ "id": "allow", "from": "nowhere", "exceptFrom": ["y"] }],
                "reaching": [{ "id": "reach", "from": "controller", "to": "domain", "exceptFrom": ["z"], "exceptTo": ["domain"] }],
                "cycles": [{ "id": "loops", "roots": "nowhere" }],
                "ignore": ["**/__mocks__/**"]
            },
            "conventions": { "rules": [
                { "type": "presence", "id": "no-dir", "roots": "nowhere", "require": [] },
                { "type": "call-obligation", "id": "calls", "roots": "pkg/*", "except": ["pkg/gone/**"], "mustCall": { "symbol": "f" } },
                { "type": "no-passthrough", "id": "forward", "roots": "pkg/*", "except": ["pkg/one/index.ts"] },
                { "type": "structure", "id": "shape", "roots": "pkg" },
                { "type": "mirror", "id": "mirrors", "roots": "pkg/*", "filePattern": "^x$", "mustExist": "y", "ignoreFiles": ["pkg/gone.ts"] }
            ] }
        }"#,
        FILES,
    );
    let (code, out, err) = run(dir.path(), &["doctor"]);
    assert_eq!((code, err.as_str()), (2, ""));
    assert_eq!(
        out,
        "warning ghost-from [scope-matches-nothing] from matches no source file\n\
         warning allow [scope-matches-nothing] from matches no source file\n\
         warning loops [scope-matches-nothing] roots matches no source file\n\
         warning ghost-from [except-matches-nothing] `x` matches no source file\n\
         warning allow [except-matches-nothing] `y` matches no source file\n\
         warning reach [except-matches-nothing] `z` matches no source file\n\
         warning no-dir [scope-matches-nothing] roots select no directory\n\
         warning calls [except-matches-nothing] `pkg/gone/**` matches no file\n\
         warning mirrors [except-matches-nothing] `pkg/gone.ts` matches no file\n\
         warning rules [rules-without-a-reason] 9 rules have no why: fine, allow, reach, loops, \
         no-dir, calls, forward, shape, mirrors\n\
         warning ADR-1 [decision-scope-matches-nothing] scope matches no file\n\
         warning ADR-2 [decision-kept-by-nothing] no rule keeps it, and whyNotEnforceable does \
         not say why\n\
         warning ADR-4 [scope-no-longer-empty] scope matches files now, and notYet still says: later\n\
         warning ADR-5 [decision-kept-by-nothing] no rule keeps it, and whyNotEnforceable does \
         not say why\n\
         warning ADR-6 [decision-scope-matches-nothing] scope matches no file\n\
         error ADR-1 [unknown-refused-by] `x` is refused by `ghost`, which is no rule\n\
         error ADR-1 [unknown-supersedes] supersedes `ADR-0`, which decisions does not declare\n\
         \n17 problems\n"
    );
}

#[test]
fn warnings_fail_only_under_strict() {
    let dir = project(
        r#"{ "decisions": [{ "id": "ADR-2", "title": "Kept by nothing" }] }"#,
        FILES,
    );
    let (code, out, _) = run(dir.path(), &["doctor"]);
    assert_eq!(code, 0);
    assert!(out.ends_with("\n1 problem\n"), "{out}");
    assert_eq!(run(dir.path(), &["doctor", "--strict"]).0, 1);
}

#[test]
fn doctor_usage_help_and_config_errors() {
    let dir = project("{ \"layers\": { \"order\": [1] } }", FILES);
    assert_eq!(
        run(dir.path(), &["doctor", "--nope"]),
        (2, String::new(), format!("{}\n", sugomi::doctor::USAGE))
    );
    assert_eq!(run(dir.path(), &["doctor", "--help", "--strict"]).0, 2);
    let (code, out, _) = run(dir.path(), &["doctor", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("--verify"), "{out}");
    let (code, _, err) = run(dir.path(), &["doctor"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("error: invalid sugomi.json: layers"),
        "{err}"
    );
}

#[test]
fn verify_plants_a_violation_of_each_rule_of_layers() {
    let dir = project(
        r#"{ "layers": {
            "order": ["controller", "service", "domain"],
            "forbid": [
                { "id": "files", "from": "domain", "to": "service" },
                { "id": "glob", "from": "lib/**/*.ts", "to": "core/*" },
                { "id": "packages", "from": "domain", "packages": ["axios", "@aws-sdk/*"] },
                { "id": "excepted", "from": "domain", "to": "service", "exceptTo": ["service"] },
                { "id": "nothing", "from": "domain" },
                { "id": "no-from", "from": "lib/{a,b}", "to": "service" },
                { "id": "no-to", "from": "domain", "to": "x/{a,b}" },
                { "id": "off", "from": "domain", "to": "service", "level": "off" }
            ],
            "allow": [
                { "id": "only", "from": "domain", "only": [] },
                { "id": "no-only-from", "from": "{a,b}" }
            ],
            "reaching": [
                { "id": "chain", "from": "controller", "to": "domain" },
                { "id": "no-chain", "from": "controller", "to": "{a,b}" }
            ],
            "cycles": [
                { "id": "loops", "roots": "service" },
                { "id": "no-loops", "roots": "{a,b}" }
            ]
        } }"#,
        FILES,
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (2, ""));
    assert_eq!(
        out,
        "✓ files: fires on `domain/c.ts` importing `service/b.ts`\n\
         ✓ glob: fires on `lib/sugomi-planted.ts` importing `core/sugomi-planted/sugomi-planted.ts`\n\
         ✓ packages: fires on `domain/c.ts` importing `axios`\n\
         ? excepted: not verified: to holds no file to import\n\
         ? nothing: not verified: it names nothing to forbid\n\
         ? no-from: not verified: from holds no file to plant an import in\n\
         ? no-to: not verified: to holds no file to import\n\
         ✗ off: silent on `domain/c.ts` importing `service/b.ts`\n\
         ✓ only: fires on `domain/c.ts` importing `sugomi-planted/outside.ts`\n\
         ? no-only-from: not verified: from holds no file to plant an import in\n\
         ✓ chain: fires on `controller/a.ts → sugomi-planted/middle.ts → domain/c.ts`\n\
         ? no-chain: not verified: from or to holds no file to plant a chain in\n\
         ✓ loops: fires on `service/sugomi-planted-a.ts → service/sugomi-planted-b.ts → \
         service/sugomi-planted-a.ts`\n\
         ? no-loops: not verified: roots hold no folder to plant a loop in\n\
         \n6 enforce something, 1 enforce nothing, 7 not verified\n"
    );
}

#[test]
fn verify_plants_in_no_file_layers_ignores() {
    // An ignored file is neither checked nor counted as imported: a violation planted there would
    // say nothing of the rule.
    let dir = project(
        r#"{ "layers": {
            "forbid": [{ "id": "pure", "from": "domain", "to": "service" }],
            "cycles": [{ "id": "cycle", "roots": "service/__mocks__" }],
            "ignore": ["**/__mocks__/**"]
        } }"#,
        &[
            ("domain/__mocks__/a.ts", ""),
            ("domain/c.ts", ""),
            ("service/__mocks__/m.ts", ""),
            ("service/b.ts", ""),
        ],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ pure: fires on `domain/c.ts` importing `service/b.ts`\n\
         ? cycle: not verified: roots hold no folder to plant a loop in\n\
         \n1 enforce something, 0 enforce nothing, 1 not verified\n"
    );
}

#[test]
fn verify_plants_a_violation_of_each_rule_of_conventions() {
    let dir = project(
        r#"{ "conventions": { "rules": [
            { "type": "structure", "id": "folders", "roots": "pkg", "allowedSubfolders": ["one"] },
            { "type": "structure", "id": "files", "roots": "pkg", "filenamePatterns": ["^x$"] },
            { "type": "structure", "id": "free", "roots": "pkg" },
            { "type": "structure", "id": "skipped", "roots": "pkg/_hidden", "allowedSubfolders": [], "filenamePatterns": [] },
            { "type": "presence", "id": "require", "roots": "pkg/one", "require": ["index.ts"] },
            { "type": "presence", "id": "forbid", "roots": "pkg/one", "forbid": ["yarn.lock"] },
            { "type": "presence", "id": "any", "roots": "pkg/one", "requireAny": ["\\.ts$"] },
            { "type": "spec-pair", "id": "specs", "roots": "pkg/*" },
            { "type": "spec-pair", "id": "calcs", "roots": "pkg/*", "subfolders": ["calcs"] },
            { "type": "naming", "id": "names", "roots": "pkg/*", "filePattern": "^(?<n>x|index)\\.ts$", "mustExport": { "name": "{{n}}" } },
            { "type": "naming", "id": "no-names", "roots": "pkg/*", "filePattern": "^zzz$", "mustExport": { "name": "a" } },
            { "type": "call-obligation", "id": "calls", "roots": "pkg/*", "mustCall": { "symbol": "f" } },
            { "type": "call-obligation", "id": "no-calls", "roots": "pkg/*", "filePattern": "^zzz$", "mustCall": { "symbol": "f" } },
            { "type": "no-passthrough", "id": "forward", "roots": "pkg/*", "forms": ["wrapper"] },
            { "type": "no-passthrough", "id": "excepted", "roots": "pkg/*", "except": ["**/sugomi-planted.ts"] },
            { "type": "chokepoint", "id": "env", "roots": "pkg/*", "callee": ["process.env"], "onlyIn": [] },
            { "type": "chokepoint", "id": "markup", "roots": "pkg/*", "filePattern": "\\.tsx$", "renders": ["div"], "onlyIn": [] },
            { "type": "chokepoint", "id": "everywhere", "roots": "pkg/*", "callee": ["x"], "onlyIn": "pkg/*" },
            { "type": "chokepoint", "id": "no-name", "roots": "pkg/*", "filePattern": "\\.vue$", "callee": ["x"], "onlyIn": [] },
            { "type": "chokepoint", "id": "nothing", "roots": "pkg/*", "onlyIn": [] },
            { "type": "presence", "id": "nowhere", "roots": "nowhere", "require": ["a"] }
        ] } }"#,
        &[
            ("pkg/one/index.ts", ""),
            ("pkg/_hidden/x.ts", "export const x = 1;\nf();"),
        ],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (2, ""));
    assert_eq!(
        out,
        "✓ folders: fires on the folder `pkg/sugomi-planted-folder`\n\
         ✓ files: fires on the file `pkg/sugomi-planted.planted`\n\
         ? free: not verified: it constrains nothing\n\
         ✗ skipped: silent on the file `pkg/_hidden/sugomi-planted.planted`\n\
         ✓ require: fires on `pkg/one` without `index.ts`\n\
         ✓ forbid: fires on `pkg/one/yarn.lock`\n\
         ✓ any: fires on `pkg/one` emptied\n\
         ✓ specs: fires on `pkg/_hidden/sugomi-planted.ts` with no spec\n\
         ✓ calcs: fires on `pkg/_hidden/calcs/sugomi-planted.ts` with no spec\n\
         ✓ names: fires on `pkg/_hidden/x.ts` exporting nothing\n\
         ? no-names: not verified: no file of its roots matches filePattern\n\
         ✓ calls: fires on `pkg/_hidden/x.ts` calling nothing\n\
         ? no-calls: not verified: no file of its roots matches filePattern\n\
         ✓ forward: fires on `pkg/_hidden/sugomi-planted.ts` only forwarding\n\
         ✗ excepted: silent on `pkg/_hidden/sugomi-planted.ts` only forwarding\n\
         ✓ env: fires on `pkg/_hidden/sugomi-planted.ts` using it\n\
         ✓ markup: fires on `pkg/_hidden/sugomi-planted.tsx` using it\n\
         ? everywhere: not verified: every directory of its roots is in onlyIn\n\
         ? no-name: not verified: filePattern matches no name it can plant\n\
         ? nothing: not verified: it guards nothing\n\
         ? nowhere: not verified: roots select no directory to plant in\n\
         \n12 enforce something, 2 enforce nothing, 7 not verified\n"
    );
    let dir = project(r#"{ "conventions": { "rules": [] } }"#, &[]);
    assert_eq!(
        run(dir.path(), &["doctor", "--verify"]),
        (
            0,
            "\n0 enforce something, 0 enforce nothing, 0 not verified\n".into(),
            String::new()
        )
    );
}

#[test]
fn explain_says_what_a_rule_is_for_and_what_it_finds() {
    let dir = project(
        r#"{
            "decisions": [
                { "id": "ADR-1", "title": "The domain is pure", "why": "it is published",
                  "alternatives": [{ "option": "axios", "whyNot": "consumers inherit it" }] },
                { "id": "ADR-2", "title": "Taste", "whyNotEnforceable": "reviews keep it" },
                { "id": "ADR-3", "title": "Nothing" }
            ],
            "layers": { "order": ["controller", "service", "domain"],
                        "forbid": [{ "id": "pure", "from": "domain", "to": "service", "why": "no I/O", "decision": "ADR-1" }] },
            "conventions": { "rules": [{ "type": "presence", "id": "readme", "roots": "pkg/*", "require": ["README.md"], "decision": "ADR-1" }] }
        }"#,
        &[
            ("domain/c.ts", "\nimport '../service/b';"),
            ("service/b.ts", ""),
            ("controller/a.ts", ""),
            ("pkg/one/index.ts", ""),
        ],
    );
    assert_eq!(
        run(dir.path(), &["explain", "pure"]).1,
        "pure (layers forbid), error\n  why: no I/O\n  keeps ADR-1: The domain is pure\n  governs: domain\n\
         \x20 finds 1:\n    domain/c.ts:2 imports service/b.ts\n"
    );
    assert_eq!(
        run(dir.path(), &["explain", "readme"]).1,
        "readme (conventions presence), error\n  keeps ADR-1: The domain is pure\n  governs: pkg/*\n\
         \x20 finds 1:\n    pkg/one misses README.md\n"
    );
    assert_eq!(
        run(dir.path(), &["explain", "ADR-1"]).1,
        "ADR-1  The domain is pure\n  why: it is published\n  rejected: axios: consumers inherit it\n\
         \x20 kept by pure (layers forbid): 1 findings\n  kept by readme (conventions presence): 1 findings\n"
    );
    assert_eq!(
        run(dir.path(), &["explain", "ADR-2"]).1,
        "ADR-2  Taste\n  no rule keeps it: reviews keep it\n"
    );
    assert_eq!(
        run(dir.path(), &["explain", "ADR-3"]).1,
        "ADR-3  Nothing\n  no rule keeps it: nothing says why\n"
    );
    assert_eq!(
        run(dir.path(), &["explain", "ghost"]),
        (
            2,
            String::new(),
            "error: sugomi.json has no rule or decision `ghost`\n".into()
        )
    );
    assert_eq!(
        run(dir.path(), &["explain"]),
        (2, String::new(), format!("{}\n", sugomi::explain::USAGE))
    );
    let (code, out, _) = run(dir.path(), &["explain", "--help"]);
    assert_eq!(code, 0);
    assert!(out.ends_with(&format!("{}\n", sugomi::explain::USAGE)));
}

#[test]
fn explain_of_a_rule_with_a_decision_that_is_gone() {
    // A rule of a config whose layers fail is an error, not an explanation.
    let dir = project(r#"{ "layers": { "order": ["ghost"] } }"#, FILES);
    let (code, _, err) = run(dir.path(), &["explain", "x"]);
    assert_eq!(code, 2);
    assert!(err.contains("ghost holds no source file"), "{err}");
}

#[test]
fn explain_with_one_command_configured_and_a_rule_that_says_nothing_of_itself() {
    let dir = project(
        r#"{ "layers": { "forbid": [{ "id": "bare", "from": "domain", "to": "service" }] } }"#,
        FILES,
    );
    assert_eq!(
        run(dir.path(), &["explain", "bare"]).1,
        "bare (layers forbid), error\n  governs: domain\n  finds 0:\n"
    );
    let dir = project(
        r#"{ "conventions": { "rules": [{ "type": "presence", "id": "bare", "roots": "pkg", "level": "warn" }] } }"#,
        FILES,
    );
    assert_eq!(
        run(dir.path(), &["explain", "bare"]).1,
        "bare (conventions presence), warn\n  governs: pkg\n  finds 0:\n"
    );
    let dir = project(
        r#"{ "conventions": { "rules": [{ "type": "nope" }] } }"#,
        FILES,
    );
    let (code, _, err) = run(dir.path(), &["explain", "bare"]);
    assert_eq!(code, 2);
    assert!(err.contains("invalid sugomi.json: conventions"), "{err}");
}

#[test]
fn verify_plants_a_violation_of_each_new_kind_of_conventions() {
    let dir = project(
        r#"{ "conventions": { "rules": [
            { "type": "pair", "id": "notes", "roots": "docs/*", "filePattern": "^lesson\\.md$", "mustExist": "notes.md" },
            { "type": "pair", "id": "no-pair", "roots": "docs/*", "filePattern": "^zzz$", "mustExist": "notes.md" },
            { "type": "mirror", "id": "tests", "roots": "src", "filePattern": "^(?<n>\\w+)\\.ts$", "mustExist": "test/{{n}}.test.ts" },
            { "type": "frontmatter", "id": "front", "roots": "docs/*", "filePattern": "^lesson\\.md$", "require": ["id"] },
            { "type": "frontmatter", "id": "no-front", "roots": "docs/*", "filePattern": "^zzz$" },
            { "type": "metadata", "id": "owner", "roots": "src", "require": ["owner"] },
            { "type": "metadata", "id": "stability", "roots": "src", "oneOf": { "stability": ["stable"] } },
            { "type": "metadata", "id": "expires", "roots": "src", "deadline": ["remove-by"] },
            { "type": "metadata", "id": "asks-nothing", "roots": "src" },
            { "type": "export-shape", "id": "no-default", "roots": "src", "forbidDefault": true },
            { "type": "export-shape", "id": "one", "roots": "src", "maxExports": 1 },
            { "type": "export-shape", "id": "returns", "roots": "src", "mustReturn": ["^R$"] },
            { "type": "export-shape", "id": "shapeless", "roots": "src" },
            { "type": "frozen", "id": "legacy", "roots": "src" },
            { "type": "call-matches-export", "id": "keys", "roots": "src", "callee": "t", "argument": 1, "declaredIn": "locales/*.ts" }
        ] } }"#,
        &[
            ("docs/a/lesson.md", "---\nid: a\n---\n"),
            ("docs/a/notes.md", ""),
            (
                "src/x.ts",
                "// sugomi-owner: me\n// sugomi-stability: stable\nexport const x = 1;",
            ),
            ("test/x.test.ts", ""),
        ],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ notes: fires on `docs/a/lesson.md` without `docs/a/notes.md`\n\
         ? no-pair: not verified: no file of its roots matches filePattern\n\
         ✓ tests: fires on `src/x.ts` without `test/x.test.ts`\n\
         ✓ front: fires on `docs/a/lesson.md` with no frontmatter\n\
         ? no-front: not verified: no file of its roots matches filePattern\n\
         ✓ owner: fires on `src/x.ts` declaring nothing\n\
         ✓ stability: fires on `src/x.ts` declaring // sugomi-stability: sugomi-planted\n\
         ✓ expires: fires on `src/x.ts` declaring // sugomi-remove-by: 1970-01-01\n\
         ? asks-nothing: not verified: it asks nothing\n\
         ✓ no-default: fires on `src/sugomi-planted.ts` exporting a default\n\
         ✓ one: fires on `src/sugomi-planted.ts` exporting 2 names\n\
         ✓ returns: fires on `src/sugomi-planted.ts` exporting a function with no return type\n\
         ? shapeless: not verified: it constrains nothing\n\
         ✓ legacy: fires on `src/sugomi-planted.ts` added\n\
         ✓ keys: fires on `src/sugomi-planted.ts` calling t(\"sugomi-planted\")\n\
         \n11 enforce something, 0 enforce nothing, 4 not verified\n"
    );
    let (_, out, _) = run(dir.path(), &["doctor"]);
    assert!(
        out.contains(
            "warning legacy [frozen-with-nothing-accepted] the baseline accepts none of its \
             files, so each of today's is a finding: run `sugomi baseline`\n"
        ),
        "{out}"
    );
    run(dir.path(), &["baseline"]);
    let (_, out, _) = run(dir.path(), &["doctor"]);
    assert!(!out.contains("frozen-with-nothing-accepted"), "{out}");
}

#[test]
fn verify_plants_in_another_folder_than_the_one_a_capture_names() {
    // `<f>` of exceptTo is the folder of the importing file: the planted import goes to another.
    let dir = project(
        r#"{ "layers": {
            "forbid": [{ "id": "islands", "from": "features/<f>", "to": "features", "exceptTo": ["features/<f>"] }],
            "reaching": [{ "id": "far", "from": "features/<f>", "to": "features", "exceptTo": ["features/<f>"] }]
        } }"#,
        &[("features/cart/a.ts", ""), ("features/checkout/c.ts", "")],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ islands: fires on `features/cart/a.ts` importing `features/checkout/c.ts`\n\
         ✓ far: fires on `features/cart/a.ts → sugomi-planted/middle.ts → features/checkout/c.ts`\n\
         \n2 enforce something, 0 enforce nothing, 0 not verified\n"
    );
}

#[test]
fn verify_plants_a_loop_through_the_files_via_only_and_via_not_leave() {
    let dir = project(
        r#"{ "layers": { "cycles": [
            { "id": "barrel", "roots": "src", "viaOnly": ["src/index.ts", "src/a.ts"], "viaNot": ["src/gen"] },
            { "id": "lonely", "roots": "src", "viaOnly": ["src/index.ts"] },
            { "id": "not-gen", "roots": "src/gen", "viaNot": ["src/gen"] }
        ] } }"#,
        &[("src/index.ts", ""), ("src/a.ts", ""), ("src/gen/g.ts", "")],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ barrel: fires on `src/a.ts → src/index.ts → src/a.ts`\n\
         ? lonely: not verified: viaOnly holds no two files to plant a loop through\n\
         ? not-gen: not verified: roots hold no folder to plant a loop in\n\
         \n1 enforce something, 0 enforce nothing, 2 not verified\n"
    );
}

#[test]
fn verify_plants_a_dynamic_import_or_one_that_resolves_to_nothing_when_a_rule_counts_only_it() {
    let dir = project(
        r#"{ "layers": { "forbid": [
            { "id": "lazy", "from": "domain", "to": "service", "dynamic": true },
            { "id": "lazy-package", "from": "domain", "packages": ["axios"], "dynamic": true },
            { "id": "eager", "from": "domain", "to": "service", "dynamic": false },
            { "id": "resolves", "from": "domain", "unresolvable": true }
        ] } }"#,
        &[("domain/c.ts", ""), ("service/b.ts", "")],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ lazy: fires on `domain/c.ts` importing `service/b.ts` with import()\n\
         ✓ lazy-package: fires on `domain/c.ts` importing `axios` with import()\n\
         ✓ eager: fires on `domain/c.ts` importing `service/b.ts`\n\
         ✓ resolves: fires on `domain/c.ts` importing `./sugomi-planted`, which resolves to no file\n\
         \n4 enforce something, 0 enforce nothing, 0 not verified\n"
    );
}

#[test]
fn verify_plants_an_import_past_the_public_api_of_a_module() {
    let dir = project(
        r#"{ "layers": { "publicApi": [
            { "id": "api", "modules": "features/<f>", "entry": ["index.ts"] },
            { "id": "all-entries", "modules": "features/<f>", "entry": ["**"] },
            { "id": "nothing", "modules": "lib", "entry": ["index.ts"] }
        ] } }"#,
        &[("features/cart/index.ts", "")],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ api: fires on `sugomi-planted/outside.ts` importing `features/cart/sugomi-planted.ts`\n\
         ? all-entries: not verified: every file of the module is an entry\n\
         ? nothing: not verified: modules hold no file to plant an import of\n\
         \n1 enforce something, 0 enforce nothing, 2 not verified\n"
    );
    let (_, out, _) = run(dir.path(), &["doctor"]);
    assert!(
        out.contains("warning nothing [scope-matches-nothing] modules matches no source file"),
        "{out}"
    );
}

#[test]
fn verify_plants_an_import_a_tag_rule_refuses() {
    let dir = project(
        r#"{ "layers": {
            "tags": { "ui": ["type:ui"], "admin": ["scope:admin"], "gone": ["scope:gone"] },
            "tagRules": [
                { "id": "ui-only-ui", "tag": "type:ui", "onlyTags": ["type:ui"] },
                { "id": "ui-not-admin", "tag": "type:ui", "notTags": ["scope:admin"] },
                { "id": "ui-not-gone", "tag": "type:ui", "notTags": ["scope:gone"] }
            ],
            "ignore": ["**/__mocks__/**"]
        } }"#,
        &[
            ("ui/__mocks__/m.ts", ""),
            ("ui/a.ts", ""),
            ("admin/b.ts", ""),
        ],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ ui-only-ui: fires on `ui/a.ts` importing `admin/b.ts`\n\
         ✓ ui-not-admin: fires on `ui/a.ts` importing `admin/b.ts`\n\
         ? ui-not-gone: not verified: no file of the tag may import one the rule refuses\n\
         \n2 enforce something, 0 enforce nothing, 1 not verified\n"
    );
    let dir = project(
        r#"{ "layers": {
            "tags": { "ui": ["type:ui"] },
            "tagRules": [{ "id": "nobody", "tag": "type:ui", "onlyTags": ["type:ui"] }]
        } }"#,
        &[("lib/a.ts", "")],
    );
    let (_, out, _) = run(dir.path(), &["doctor"]);
    assert!(
        out.contains("warning nobody [scope-matches-nothing] tag matches no source file"),
        "{out}"
    );
}

#[test]
fn verify_plants_imports_that_push_a_module_over_its_budget() {
    let dir = project(
        r#"{ "metrics": { "budgets": [
            { "id": "ce", "modules": "src/core", "maxCe": 1 },
            { "id": "ca", "modules": "src", "depth": 1, "maxCa": 2 },
            { "id": "unstable", "modules": "src/core", "maxInstability": 0.5 },
            { "id": "anything", "modules": "src/core", "maxInstability": 1 },
            { "id": "nowhere", "modules": "lib", "maxCa": 1 },
            { "id": "off", "modules": "src", "maxCa": 0, "level": "off" },
            { "id": "whole", "modules": ".", "maxCa": 0 }
        ] } }"#,
        &[
            ("src/app/main.ts", "import '../core/a';"),
            ("src/core/a.ts", "import './b';"),
            ("src/core/b.ts", ""),
        ],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ ce: fires on `src/core` importing 2 files outside it\n\
         ✓ ca: fires on `src/app` imported by 3 files outside it\n\
         ✓ unstable: fires on `src/core` importing 2 files outside it\n\
         ? anything: not verified: no module can pass a maxInstability of 1\n\
         ? nowhere: not verified: modules holds no source\n\
         ? off: not verified: it is off\n\
         ? whole: not verified: the project is one module, with nothing outside it\n\
         \n3 enforce something, 0 enforce nothing, 4 not verified\n"
    );
}

#[test]
fn verify_plants_an_import_between_files_of_different_owners() {
    let dir = project(
        r#"{ "layers": { "owners": { "id": "teams", "shared": ["gone"] }, "ignore": ["**/__mocks__/**"] } }"#,
        &[
            ("CODEOWNERS", "a/ @a\nb/ @b\n"),
            ("a/__mocks__/m.ts", ""),
            ("a/x.ts", ""),
            ("b/y.ts", ""),
        ],
    );
    let (code, out, err) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "✓ teams: fires on `a/x.ts` importing `b/y.ts`\n\
         \n1 enforce something, 0 enforce nothing, 0 not verified\n"
    );
    let (_, out, _) = run(dir.path(), &["doctor"]);
    assert!(
        out.contains("warning teams [except-matches-nothing] `gone` matches no source file"),
        "{out}"
    );
    std::fs::write(dir.path().join("CODEOWNERS"), "* @a\n").unwrap();
    let (_, out, _) = run(dir.path(), &["doctor", "--verify"]);
    assert_eq!(
        out,
        "? teams: not verified: no two files of different owners to plant an import in\n\
         \n0 enforce something, 0 enforce nothing, 1 not verified\n"
    );
}

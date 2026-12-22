//! `sugomi conventions`: the conventions of `sugomi.json` that are not about imports.

use std::path::Path;

/// A project with `rules` as the rules of its `conventions` section, and `files`.
fn project(rules: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    section(&format!(r#"{{ "rules": {rules} }}"#), files)
}

/// A project with `conventions` as its `conventions` section, and `files`.
fn section(conventions: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "sugomi.json",
        &format!(r#"{{ "conventions": {conventions} }}"#),
    );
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

fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = conventions::cli::run(&args, root, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// The findings, one by line without the counts, of `sugomi conventions` in `root`.
fn findings(root: &Path) -> Vec<String> {
    let (code, out, err) = run(root, &[]);
    assert_eq!(err, "");
    if out == "No findings.\n" {
        assert_eq!(code, 0);
        return Vec::new();
    }
    let (lines, _) = out.rsplit_once("\n\n").unwrap();
    lines
        .lines()
        .filter(|line| !line.starts_with("  why: "))
        .map(str::to_string)
        .collect()
}

#[test]
fn structure_says_which_folders_and_files_a_directory_may_hold() {
    let dir = section(
        r#"{
            "skipDirs": { "prefixes": ["_", "__"], "globs": ["src/domain/legacy"] },
            "rules": [
                { "type": "structure", "id": "entity", "roots": "src/domain/*",
                  "allowedSubfolders": ["calcs", "types"], "warnSubfolders": ["services"],
                  "subfolderPatterns": ["^v\\d+$"], "filenamePatterns": ["^index\\.ts$"] },
                { "type": "structure", "id": "leaf", "roots": "src/leaf", "allowedSubfolders": [] },
                { "type": "structure", "id": "open", "roots": "src/open", "warnSubfolders": ["old"] },
                { "type": "structure", "id": "pattern", "roots": "src/pattern", "subfolderPatterns": ["^\\d+$"] },
                { "type": "structure", "id": "no-files", "roots": "src/empty", "filenamePatterns": [] }
            ]
        }"#,
        &[
            ("src/domain/user/index.ts", ""),
            ("src/domain/user/extra.ts", ""),
            ("src/domain/user/calcs/a.ts", ""),
            ("src/domain/user/services/b.ts", ""),
            ("src/domain/user/v2/c.ts", ""),
            ("src/domain/user/_helpers/d.ts", ""),
            ("src/domain/user/__mocks__/e.ts", ""),
            ("src/domain/user/adapters/f.ts", ""),
            ("src/domain/_shared/x/g.ts", ""),
            ("src/domain/legacy/x/g.ts", ""),
            ("src/leaf/a/b.ts", ""),
            ("src/open/a/b.ts", ""),
            ("src/open/old/b.ts", ""),
            ("src/pattern/12/a.ts", ""),
            ("src/pattern/ab/a.ts", ""),
            ("src/empty/a.ts", ""),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "src/domain/user/adapters is not a subfolder src/domain/user may hold: expected calcs, \
             types, /^v\\d+$/ (entity)",
            "src/domain/user/extra.ts is not a file name src/domain/user may hold (entity)",
            "warning: src/domain/user/services is a subfolder only tolerated here (entity)",
            "src/empty/a.ts is not a file name src/empty may hold (no-files)",
            "src/leaf/a is not a subfolder src/leaf may hold: expected none (leaf)",
            "warning: src/open/old is a subfolder only tolerated here (open)",
            "src/pattern/ab is not a subfolder src/pattern may hold: expected /^\\d+$/ (pattern)",
        ]
    );
}

#[test]
fn presence_says_which_files_a_directory_must_and_may_not_hold() {
    let dir = project(
        r#"[
            { "type": "presence", "id": "package", "roots": "packages/*",
              "require": ["package.json", "tsconfig.json"], "requireAny": ["\\.md$"] },
            { "type": "presence", "id": "one-manager", "roots": ".",
              "require": ["pnpm-lock.yaml"], "forbid": ["package-lock.json", "yarn.lock"] }
        ]"#,
        &[
            ("packages/a/package.json", "{}"),
            ("packages/a/tsconfig.json", "{}"),
            ("packages/a/README.md", ""),
            ("packages/b/package.json", "{}"),
            ("package-lock.json", "{}"),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            ". misses pnpm-lock.yaml (one-manager)",
            "package-lock.json may not be here (one-manager)",
            "packages/b misses tsconfig.json (package)",
            "packages/b has no file matching /\\.md$/ (package)",
        ]
    );
}

#[test]
fn spec_pair_asks_each_unit_for_its_spec() {
    let dir = project(
        r#"[
            { "type": "spec-pair", "id": "calcs", "roots": "src/*", "subfolders": ["calcs"],
              "specMarkers": ["unit.spec"], "skipTypeOnly": true, "requireNonEmptySpec": true,
              "specDirs": ["__tests__"], "ignoreFiles": ["**/generated.ts"] },
            { "type": "spec-pair", "id": "here", "roots": "lib" }
        ]"#,
        &[
            ("src/user/calcs/total.ts", "export const total = 1;"),
            ("src/user/calcs/total.unit.spec.ts", "it('adds', () => {});"),
            ("src/user/calcs/group/nested.ts", "export const nested = 1;"),
            ("src/user/calcs/types.ts", "export type T = 1;"),
            ("src/user/calcs/index.ts", "export * from './total';"),
            ("src/user/calcs/generated.ts", "export const g = 1;"),
            ("src/user/calcs/empty.ts", "export const e = 1;"),
            (
                "src/user/calcs/empty.unit.spec.ts",
                "describe('e', () => {});",
            ),
            ("src/user/calcs/moved.ts", "export const m = 1;"),
            (
                "src/user/calcs/__tests__/moved.unit.spec.ts",
                "test('m', () => {});",
            ),
            ("src/user/calcs/intg.ts", "export const i = 1;"),
            ("src/user/calcs/intg.intg.spec.ts", "test('i', () => {});"),
            ("src/user/calcs/broken.ts", "export const = ;"),
            ("src/user/calcs/notes.md", ""),
            ("src/user/other/free.ts", "export const f = 1;"),
            ("lib/a.js", "module.exports = 1;"),
            ("lib/a.test.jsx", ""),
            ("lib/b.ts", ""),
            ("lib/deep/c.ts", ""),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "lib/b.ts has no spec: expected b.spec.ts (here)",
            "src/user/calcs/broken.ts has no spec: expected broken.unit.spec.ts (calcs)",
            "src/user/calcs/empty.ts has a spec with no it() or test(): \
             src/user/calcs/empty.unit.spec.ts (calcs)",
            "src/user/calcs/group/nested.ts has no spec: expected nested.unit.spec.ts (calcs)",
            "src/user/calcs/intg.intg.spec.ts has no spec: expected intg.intg.spec.unit.spec.ts (calcs)",
            "src/user/calcs/intg.ts has no spec: expected intg.unit.spec.ts (calcs)",
        ]
    );
}

#[test]
fn naming_asks_each_file_for_the_export_its_path_names() {
    let dir = project(
        r#"[
            { "type": "naming", "id": "repository", "roots": "src/Entities/*",
              "dirPattern": "^(?<entity>[A-Za-z]+)$", "filePattern": "^(?<action>[a-z-]+)\\.ts$",
              "mustExport": { "kind": ["function", "arrow"], "name": "{{pascal(entity)}}{{pascal(action)}}Repository" },
              "ignoreFiles": ["**/skip.ts"] },
            { "type": "naming", "id": "tool", "roots": "tools", "filePattern": "^(?<tool>[a-z]+)\\.tool\\.ts$",
              "mustExport": { "kind": "const", "name": "{{constant(tool)}}_TOOL", "annotation": ["Tool", "Tool<{{pascal(tool)}}>"] } },
            { "type": "naming", "id": "anything", "roots": "any", "filePattern": "^(?<n>\\w+)\\.ts$",
              "mustExport": { "name": "{{n}}" } }
        ]"#,
        &[
            (
                "src/Entities/Order/fetch-by-id.ts",
                "export function OrderFetchByIdRepository() {}",
            ),
            (
                "src/Entities/Order/insert.ts",
                "export const OrderInsertRepository = () => {};",
            ),
            (
                "src/Entities/Order/delete.ts",
                "export class OrderDeleteRepository {}",
            ),
            (
                "src/Entities/Order/update.ts",
                "export function update() {}",
            ),
            ("src/Entities/Order/skip.ts", ""),
            ("src/Entities/Order/index.ts", ""),
            ("src/Entities/Order/Helper.ts", ""),
            ("src/Entities/Order/broken.ts", "export const = ;"),
            ("src/Entities/Order/notes.md", ""),
            ("src/Entities/order-2/insert.ts", ""),
            (
                "tools/search.tool.ts",
                "export const SEARCH_TOOL: Tool<\n  Search\n> = {};",
            ),
            ("tools/fetch.tool.ts", "export const FETCH_TOOL = {};"),
            ("any/thing.ts", "export type thing = 1;"),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "src/Entities/Order/delete.ts exports OrderDeleteRepository as class, not function or \
             arrow (repository)",
            "src/Entities/Order/update.ts exports no OrderUpdateRepository (repository)",
            "tools/fetch.tool.ts exports FETCH_TOOL without the annotation Tool or Tool<Fetch> (tool)",
        ]
    );
}

#[test]
fn call_obligation_asks_each_file_to_call_an_imported_function() {
    let dir = project(
        r#"[
            { "type": "call-obligation", "id": "route", "roots": "http/**",
              "filePattern": "^(get|post)\\.ts$", "except": ["http/auth/**"],
              "mustCall": { "symbol": "useCaseRoute", "importedFrom": "../helpers" } },
            { "type": "call-obligation", "id": "request", "roots": "entities/*",
              "whenImporting": "entities/connection.ts",
              "mustCall": { "symbol": "http.request" } }
        ]"#,
        &[
            (
                "http/user/get.ts",
                "import { useCaseRoute } from '../helpers';\nuseCaseRoute();",
            ),
            (
                "http/user/post.ts",
                "import { useCaseRoute } from '../helpers';",
            ),
            (
                "http/order/get.ts",
                "import { useCaseRoute } from '../../helpers';\nuseCaseRoute();",
            ),
            ("http/order/schema.ts", ""),
            ("http/order/notes.md", ""),
            ("http/order/post.ts", "export const = ;"),
            ("http/auth/get.ts", ""),
            ("http/helpers.ts", "export const useCaseRoute = () => {};"),
            (
                "entities/connection.ts",
                "export const http = { request() {} };",
            ),
            (
                "entities/user/read.ts",
                "import { http } from '../connection';\nhttp.get();",
            ),
            (
                "entities/user/write.ts",
                "import { http } from '../connection';\nhttp.request();",
            ),
            ("entities/user/pure.ts", "export const a = 1;"),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "entities/user/read.ts never calls http.request (request)",
            "http/order/get.ts does not import useCaseRoute from ../helpers (route)",
            "http/user/post.ts never calls useCaseRoute (route)",
        ]
    );
}

#[test]
fn no_passthrough_reports_the_files_that_only_forward_another() {
    let dir = project(
        r#"[
            { "type": "no-passthrough", "id": "whole", "roots": "src/**", "except": ["src/keep.ts"] },
            { "type": "no-passthrough", "id": "partial", "roots": "lib", "allowPartial": false,
              "forms": ["reexport"], "allowPackageEntrypoints": false }
        ]"#,
        &[
            (
                "src/package.json",
                r#"{ "main": "./index.ts", "exports": { ".": ["./entry.ts"] }, "types": 1 }"#,
            ),
            ("package.json", "not json"),
            ("src/index.ts", "export * from './a';"),
            ("src/entry.ts", "export * from './a';"),
            // A barrel is the entry of its folder, as a package's main is of the package.
            ("src/sub/index.ts", "export * from '../a';"),
            ("lib/index.ts", "export * from './a';"),
            (
                "src/barrel.ts",
                "export { a } from './a';\nexport * from './b';",
            ),
            ("src/keep.ts", "export * from './a';"),
            (
                "src/alias.ts",
                "import { a } from './a';\nexport const b = a;",
            ),
            (
                "src/mixed.ts",
                "export * from './a';\nexport const own = 1;",
            ),
            ("src/broken.ts", "export const = ;"),
            ("src/notes.md", ""),
            ("lib/package.json", r#"{ "main": "mixed.ts" }"#),
            (
                "lib/mixed.ts",
                "export * from './a';\nexport const own = 1;",
            ),
            (
                "lib/alias.ts",
                "import { a } from './a';\nexport const b = a;",
            ),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "lib/index.ts forwards * (reexport) (partial)",
            "lib/mixed.ts forwards * (reexport) (partial)",
            "src/alias.ts only forwards: b (alias) (whole)",
            "src/barrel.ts only forwards: a (reexport), * (reexport) (whole)",
        ]
    );
}

#[test]
fn chokepoint_keeps_a_capability_in_some_directories() {
    let dir = project(
        r#"[
            { "type": "chokepoint", "id": "env", "roots": "src/**", "callee": ["process.env", "new Pool"],
              "onlyIn": ["src/config"], "level": "warn" },
            { "type": "chokepoint", "id": "markup", "roots": "src/**", "filePattern": "\\.tsx$",
              "renders": ["div"], "onlyIn": "src/ui/**" },
            { "type": "chokepoint", "id": "ledger", "roots": "src/**", "callee": ["Ledger.post"],
              "importedFrom": "@org/accounting", "onlyIn": [] }
        ]"#,
        &[
            ("src/config/env.ts", "export const home = process.env.HOME;"),
            (
                "src/app/a.ts",
                "\nconst h = process.env.HOME;\nconst p = new Pool();\nprocessing.env;",
            ),
            (
                "src/app/b.tsx",
                "export const B = () => <div><Card /></div>;",
            ),
            ("src/app/h.tsx", "export const H = () => <Card />;"),
            ("src/ui/card/c.tsx", "export const Card = () => <div />;"),
            ("src/ui/d.ts", "const p = process.env;"),
            (
                "src/pay/e.ts",
                "import { Ledger } from '@org/accounting';\nLedger.post();",
            ),
            (
                "src/pay/f.ts",
                "import { Ledger } from './ledger';\nLedger.post();",
            ),
            ("src/pay/g.ts", "export const = ;"),
            ("src/pay/notes.md", ""),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "warning: src/app/a.ts:2 uses process.env (env)",
            "warning: src/app/a.ts:3 uses new Pool (env)",
            "src/app/b.tsx:1 renders <div> (markup)",
            "src/pay/e.ts:2 uses Ledger.post (ledger)",
            "warning: src/ui/d.ts:1 uses process.env (env)",
        ]
    );
}

#[test]
fn rules_that_are_off_and_ignored_files_are_left_out() {
    let dir = section(
        r#"{
            "ignore": ["**/build/**"],
            "rules": [
                { "type": "presence", "roots": "pkg", "require": ["a.md"], "level": "off" },
                { "type": "structure", "roots": "pkg", "allowedSubfolders": [], "decision": "ADR-1",
                  "why": "flat" }
            ]
        }"#,
        &[("pkg/build/x.js", ""), ("pkg/src/y.js", "")],
    );
    write(
        dir.path(),
        "sugomi.json",
        r#"{
            "decisions": [{ "id": "ADR-1", "title": "Flat" }],
            "conventions": {
                "ignore": ["**/build/**"],
                "rules": [
                    { "type": "presence", "roots": "pkg", "require": ["a.md"], "level": "off" },
                    { "type": "structure", "roots": "pkg", "allowedSubfolders": [], "decision": "ADR-1", "why": "flat" }
                ]
            }
        }"#,
    );
    assert_eq!(
        run(dir.path(), &[]),
        (
            1,
            "pkg/src is not a subfolder pkg may hold: expected none (structure[1], ADR-1)\n  \
             why: flat\n\nerrors: 1, warnings: 0\n"
                .into(),
            String::new()
        )
    );
}

#[test]
fn a_config_error_says_what_is_wrong() {
    let dir = tempfile::tempdir().unwrap();
    let (code, _, err) = run(dir.path(), &[]);
    assert_eq!(code, 2);
    assert!(err.ends_with("sugomi.json not found\n"), "{err}");
    for (rules, error) in [
        (
            r#"[{ "type": "size", "roots": "a" }]"#,
            "unknown variant `size`",
        ),
        (
            r#"[{ "type": "presence", "roots": "a", "extra": 1 }]"#,
            "unknown field `extra`",
        ),
        (
            r#"[{ "type": "presence", "roots": "a", "require": ["a/b"] }]"#,
            "require takes names, not paths: `a/b`",
        ),
        (
            r#"[{ "type": "presence", "roots": "a", "forbid": ["a/b"] }]"#,
            "forbid takes names",
        ),
        (
            r#"[{ "type": "presence", "roots": "a", "requireAny": ["("] }]"#,
            "invalid regex `(`",
        ),
        (
            r#"[{ "type": "presence", "roots": "a[" }]"#,
            "invalid glob `a[`",
        ),
        (
            r#"[{ "type": "presence", "id": "x", "roots": "a" }, { "type": "presence", "id": "x", "roots": "b" }]"#,
            "the id `x` names two rules",
        ),
        (
            r#"[{ "type": "structure", "roots": "a", "subfolderPatterns": ["("] }]"#,
            "invalid regex",
        ),
        (
            r#"[{ "type": "structure", "roots": "a", "filenamePatterns": ["("] }]"#,
            "invalid regex",
        ),
        (
            r#"[{ "type": "spec-pair", "roots": "a", "specDirs": ["a/b"] }]"#,
            "specDirs takes names",
        ),
        (
            r#"[{ "type": "spec-pair", "roots": "a", "ignoreFiles": ["a["] }]"#,
            "invalid glob",
        ),
        (
            r#"[{ "type": "naming", "roots": "a", "filePattern": "(", "mustExport": { "name": "x" } }]"#,
            "invalid regex",
        ),
        (
            r#"[{ "type": "naming", "roots": "a", "filePattern": "a", "dirPattern": "(", "mustExport": { "name": "x" } }]"#,
            "invalid regex",
        ),
        (
            r#"[{ "type": "naming", "roots": "a", "filePattern": "a", "mustExport": { "name": "x", "kind": "func" } }]"#,
            "unknown export kind `func`",
        ),
        (
            r#"[{ "type": "naming", "roots": "a", "filePattern": "(?<n>a)", "dirPattern": "(?<n>a)", "mustExport": { "name": "x" } }]"#,
            "the group `n` is in filePattern and dirPattern",
        ),
        (
            r#"[{ "type": "naming", "roots": "a", "filePattern": "(?<n>a)", "mustExport": { "name": "{{title(n)}}" } }]"#,
            "unknown case `title`",
        ),
        (
            r#"[{ "type": "naming", "roots": "a", "filePattern": "(?<n>a)", "mustExport": { "name": "x", "annotation": "{{m}}" } }]"#,
            "names no group of the patterns: `m`",
        ),
        (
            r#"[{ "type": "naming", "roots": "a", "filePattern": "a", "mustExport": { "name": "x" }, "ignoreFiles": ["a["] }]"#,
            "invalid glob",
        ),
        (
            r#"[{ "type": "call-obligation", "roots": "a", "filePattern": "(", "mustCall": { "symbol": "f" } }]"#,
            "invalid regex",
        ),
        (
            r#"[{ "type": "call-obligation", "roots": "a", "whenImporting": "a[", "mustCall": { "symbol": "f" } }]"#,
            "invalid glob",
        ),
        (
            r#"[{ "type": "call-obligation", "roots": "a", "except": ["a["], "mustCall": { "symbol": "f" } }]"#,
            "invalid glob",
        ),
        (
            r#"[{ "type": "no-passthrough", "roots": "a", "forms": ["proxy"] }]"#,
            "unknown form `proxy`",
        ),
        (
            r#"[{ "type": "no-passthrough", "roots": "a", "except": ["a["] }]"#,
            "invalid glob",
        ),
        (
            r#"[{ "type": "chokepoint", "roots": "a", "onlyIn": "a[" }]"#,
            "invalid glob",
        ),
        (
            r#"[{ "type": "chokepoint", "roots": "a", "onlyIn": "b", "filePattern": "(" }]"#,
            "invalid regex",
        ),
        (
            r#"[{ "type": "presence", "roots": "a", "decision": "ADR-9" }]"#,
            "keeps the decision `ADR-9`, which decisions does not declare",
        ),
    ] {
        let dir = project(rules, &[]);
        let (code, _, err) = run(dir.path(), &[]);
        assert_eq!(code, 2, "{rules}");
        assert!(err.contains(error), "{rules}: {err}");
    }
    for conventions in [
        r#"{ "skipDirs": { "globs": ["a["] } }"#,
        r#"{ "ignore": ["a["] }"#,
    ] {
        let (_, _, err) = run(section(conventions, &[]).path(), &[]);
        assert!(err.contains("invalid glob"), "{err}");
    }
}

#[test]
fn help_usage_and_filters() {
    let dir = project(
        r#"[{ "type": "presence", "roots": ["a", "b/"], "require": ["x"] }]"#,
        &[("a/y", ""), ("b/y", "")],
    );
    let (code, out, _) = run(dir.path(), &["--help"]);
    assert_eq!(code, 0);
    assert!(
        out.ends_with(&format!("{}\n", conventions::cli::usage())),
        "{out}"
    );
    assert_eq!(
        run(dir.path(), &["--nope"]),
        (2, String::new(), format!("{}\n", conventions::cli::usage()))
    );
    assert_eq!(
        run(dir.path(), &["--summary", "--paths", "a"]),
        (
            1,
            "    1  presence[0]\n\nerrors: 1, warnings: 0\n".into(),
            String::new()
        )
    );
    let (code, _, err) = run(dir.path(), &["--since", "nope"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: "), "{err}");
}

#[test]
fn a_rule_without_an_id_is_named_by_its_type_and_place() {
    let dir = project(
        r#"[
            { "type": "structure", "roots": "s", "allowedSubfolders": [] },
            { "type": "presence", "roots": "s", "require": ["x"] },
            { "type": "spec-pair", "roots": "s" },
            { "type": "naming", "roots": "s", "filePattern": "^a\\.ts$", "mustExport": { "name": "A" } },
            { "type": "call-obligation", "roots": "s", "mustCall": { "symbol": "f" } },
            { "type": "no-passthrough", "roots": "s" },
            { "type": "chokepoint", "roots": "s", "callee": ["g"], "onlyIn": [] }
        ]"#,
        &[("s/a.ts", "export * from './b';\ng();"), ("s/d/b.ts", "")],
    );
    let mut rules: Vec<String> = findings(dir.path())
        .iter()
        .map(|line| {
            line.rsplit_once(" (")
                .unwrap()
                .1
                .trim_end_matches(')')
                .to_string()
        })
        .collect();
    rules.sort();
    rules.dedup();
    assert_eq!(
        rules,
        [
            "call-obligation[4]",
            "chokepoint[6]",
            "naming[3]",
            "no-passthrough[5]",
            "presence[1]",
            "spec-pair[2]",
            "structure[0]"
        ]
    );
}

#[test]
fn pair_asks_a_file_for_its_companion_and_mirror_for_its_counterpart() {
    let dir = project(
        r#"[
            { "type": "pair", "id": "notes", "roots": "lessons/*",
              "filePattern": "^lesson\\.md$", "mustExist": "notes.md" },
            { "type": "pair", "id": "up", "roots": "lessons/*/sketches",
              "filePattern": "\\.ino$", "mustExist": "../lesson.md" },
            { "type": "pair", "id": "above", "roots": ".",
              "filePattern": "^top\\.md$", "mustExist": "../x.md" },
            { "type": "mirror", "id": "tests-mirror-src", "roots": "src/**",
              "filePattern": "^(?<name>[a-z-]+)\\.ts$",
              "mustExist": "test/{{raw(subpath)}}/{{raw(name)}}.test.ts" },
            { "type": "mirror", "id": "by-folder", "roots": "docs/*",
              "filePattern": "^index\\.md$", "mustExist": "assets/{{kebab(dirname)}}" }
        ]"#,
        &[
            ("lessons/one/lesson.md", ""),
            ("lessons/one/notes.md", ""),
            ("lessons/two/lesson.md", ""),
            ("lessons/two/sketches/blink.ino", ""),
            ("lessons/three/sketches/blink.ino", ""),
            ("top.md", ""),
            ("src/x.ts", ""),
            ("src/a/b/y.ts", ""),
            ("src/a/Z.ts", ""),
            ("test/x.test.ts", ""),
            ("docs/MyGuide/index.md", ""),
            ("assets/my-guide/logo.png", ""),
            ("docs/Other/index.md", ""),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "docs/Other/index.md has no counterpart assets/other (by-folder)",
            "lessons/three/sketches/blink.ino has no companion lessons/three/lesson.md (up)",
            "lessons/two/lesson.md has no companion lessons/two/notes.md (notes)",
            "src/a/b/y.ts has no counterpart test/a/b/y.test.ts (tests-mirror-src)",
        ]
    );
}

#[test]
fn pair_and_mirror_leave_out_the_files_they_ignore() {
    let dir = project(
        r#"[
            { "type": "pair", "id": "notes", "roots": "lessons/*",
              "filePattern": "^lesson\\.md$", "mustExist": "notes.md",
              "ignoreFiles": ["lessons/draft/**"] },
            { "type": "mirror", "id": "tests-mirror-src", "roots": "src/**",
              "filePattern": "^(?<name>[a-z-]+)\\.ts$",
              "mustExist": "test/{{raw(subpath)}}/{{raw(name)}}.test.ts",
              "ignoreFiles": ["**/types.ts", "src/constants.ts"] }
        ]"#,
        &[
            ("lessons/one/lesson.md", ""),
            ("lessons/draft/lesson.md", ""),
            ("src/x.ts", ""),
            ("src/types.ts", ""),
            ("src/a/types.ts", ""),
            ("src/constants.ts", ""),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "lessons/one/lesson.md has no companion lessons/one/notes.md (notes)",
            "src/x.ts has no counterpart test/x.test.ts (tests-mirror-src)",
        ]
    );
}

#[test]
fn frontmatter_and_metadata_ask_a_file_to_declare_facts_about_itself() {
    let dir = project(
        r#"[
            { "type": "frontmatter", "id": "lesson-frontmatter", "roots": "lessons/*",
              "filePattern": "^lesson\\.md$", "require": ["id", "level"],
              "oneOf": { "level": ["1", "2"] }, "equals": { "id": "{{raw(dirname)}}" } },
            { "type": "metadata", "id": "owned", "roots": "src/**",
              "require": ["owner"], "oneOf": { "stability": ["stable", "experimental"] } },
            { "type": "metadata", "id": "expires", "roots": "src/beta",
              "deadline": ["remove-by"] }
        ]"#,
        &[
            (
                "lessons/blink/lesson.md",
                "---\nid: blink\nlevel: 1\n---\n# Blink",
            ),
            (
                "lessons/fade/lesson.md",
                "---\nid: other\nlevel: '3'\n---\n",
            ),
            ("lessons/none/lesson.md", "# No block"),
            ("lessons/bad/lesson.md", "---\nid blink\n---\n"),
            (
                "src/pay.ts",
                "// sugomi-owner: payments\n// sugomi-stability: stable\nexport {};",
            ),
            ("src/free.ts", "export {};\n// sugomi-owner: late\n"),
            (
                "src/beta/old.ts",
                "// sugomi-owner: a\n// sugomi-remove-by: 2026-12-01\n",
            ),
            (
                "src/beta/soon.ts",
                "// sugomi-owner: a\n// sugomi-remove-by: 2027-01-15\n",
            ),
            (
                "src/beta/odd.ts",
                "// sugomi-owner: a\n// sugomi-stability: wild\n// sugomi-remove-by: soon\n",
            ),
            ("src/beta/notes.md", ""),
        ],
    );
    let (_, out, _) = run(dir.path(), &["--as-of", "2027-01-15"]);
    let lines: Vec<&str> = out.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(
        lines,
        [
            "lessons/bad/lesson.md has a frontmatter that is not YAML: line 2 is not `key: value` (lesson-frontmatter)",
            "lessons/fade/lesson.md:2 declares `id` as `other`, not `fade` (lesson-frontmatter)",
            "lessons/fade/lesson.md:3 declares `level` as `3`, not one of 1, 2 (lesson-frontmatter)",
            "lessons/none/lesson.md has no frontmatter (lesson-frontmatter)",
            "src/beta/odd.ts:2 declares `stability` as `wild`, not one of stable, experimental (owned)",
            "src/beta/odd.ts:3 declares `remove-by` as `soon`, not a day as YYYY-MM-DD (expires)",
            "src/beta/old.ts:2 `remove-by` was `2026-12-01`, 45 days ago (expires)",
            "src/free.ts declares no `owner` (owned)",
            "src/free.ts:2 declares `owner` below the first statement, where it is not read (owned)",
            "errors: 9, warnings: 0",
        ]
    );
    let (code, out, _) = run(dir.path(), &["--as-of", "2026-12-01", "--summary"]);
    assert_eq!(code, 1);
    assert!(out.contains("    1  expires\n"), "{out}");
    assert_eq!(run(dir.path(), &["--as-of", "tomorrow"]).0, 2);
}

#[test]
fn export_shape_asks_what_a_file_exposes() {
    let dir = project(
        r#"[
            { "type": "export-shape", "id": "use-cases", "roots": "src/use-cases",
              "forbidDefault": true, "maxExports": 1,
              "mustReturn": ["^ResponsePattern<.+,.+>$", "^Promise<ResponsePattern<.+,.+>>$"] }
        ]"#,
        &[
            (
                "src/use-cases/good.ts",
                "export type Deps = {};\nexport interface I {}\n\
                 export async function run(d: Deps): Promise<ResponsePattern<A, B>> { return x; }",
            ),
            (
                "src/use-cases/default.ts",
                "const a = 1;\nexport default a;",
            ),
            (
                "src/use-cases/named-default.ts",
                "const a = 1;\nexport { a as default };",
            ),
            (
                "src/use-cases/many.ts",
                "export const run = (): ResponsePattern<A, B> => x;\nexport const other = 1;",
            ),
            (
                "src/use-cases/bare.ts",
                "export const run = function () { return { ok: true }; };",
            ),
            (
                "src/use-cases/wrong.ts",
                "export function run(): boolean { return true; }",
            ),
            ("src/use-cases/broken.ts", "export const = ;"),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "src/use-cases/bare.ts exports run with no return type: expected \
             /^ResponsePattern<.+,.+>$/ or /^Promise<ResponsePattern<.+,.+>>$/ (use-cases)",
            "src/use-cases/default.ts:2 exports a default (use-cases)",
            "src/use-cases/many.ts exports 2 runtime names, more than 1 (use-cases)",
            "src/use-cases/named-default.ts exports a default (use-cases)",
            "src/use-cases/wrong.ts exports run returning boolean, not \
             /^ResponsePattern<.+,.+>$/ or /^Promise<ResponsePattern<.+,.+>>$/ (use-cases)",
        ]
    );
}

#[test]
fn frozen_reports_each_file_and_call_matches_export_each_name_asked_for() {
    let dir = project(
        r#"[
            { "type": "frozen", "id": "legacy-is-closed", "roots": "legacy/**" },
            { "type": "call-matches-export", "id": "every-key-exists", "roots": "app/**",
              "callee": "i18n.t", "declaredIn": "locales/*.ts", "reportUncalled": true },
            { "type": "call-matches-export", "id": "second", "roots": "app",
              "callee": "job", "argument": 1, "declaredIn": ["jobs/**"] }
        ]"#,
        &[
            ("legacy/a.ts", ""),
            ("legacy/sub/b.md", ""),
            (
                "app/page.ts",
                "i18n.t('title');\ni18n.t(`missing`);\ni18n.t(key);\nother.t('x');",
            ),
            (
                "app/run.ts",
                "job(1, 'send');\njob(2, \"nope\");\njob('x');",
            ),
            (
                "locales/en.ts",
                "export const title = 'Title';\nexport const unused = '';",
            ),
            ("jobs/send.ts", "export function send() {}"),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "app/page.ts:2 calls i18n.t(\"missing\"), which nothing exports (every-key-exists)",
            "app/run.ts:2 calls job(\"nope\"), which nothing exports (second)",
            "legacy/a.ts is new in a frozen directory (legacy-is-closed)",
            "legacy/sub/b.md is new in a frozen directory (legacy-is-closed)",
            "locales/en.ts exports unused, which no i18n.t calls (every-key-exists)",
        ]
    );
}

#[test]
fn the_new_kinds_refuse_a_config_they_cannot_keep() {
    for (rule, error) in [
        (
            r#"{ "type": "mirror", "roots": ".", "filePattern": "x", "mustExist": "{{raw(name)}}" }"#,
            "`{{raw(name)}}` names no group of the patterns: `name`",
        ),
        (
            r#"{ "type": "frontmatter", "roots": ".", "filePattern": "x", "equals": { "id": "{{raw(name)}}" } }"#,
            "`{{raw(name)}}` names no group of the patterns: `name`",
        ),
        (
            r#"{ "type": "metadata", "roots": ".", "require": ["allowed"] }"#,
            "the key `allowed` reads as a sugomi-allow comment, which is never a claim",
        ),
        (
            r#"{ "type": "pair", "roots": ".", "filePattern": "(", "mustExist": "x" }"#,
            "invalid regex `(`",
        ),
        (
            r#"{ "type": "export-shape", "roots": ".", "mustReturn": ["("] }"#,
            "invalid regex `(`",
        ),
        (
            r#"{ "type": "call-matches-export", "roots": ".", "callee": "t", "declaredIn": "[" }"#,
            "invalid glob `[`",
        ),
    ] {
        let dir = project(&format!("[{rule}]"), &[]);
        let (code, _, err) = run(dir.path(), &[]);
        assert_eq!(
            (code, err),
            (
                2,
                format!("error: invalid sugomi.json: conventions: {error}\n")
            ),
            "{rule}"
        );
    }
}

#[test]
fn what_a_file_imports_narrows_any_rule() {
    let dir = project(
        r#"[
            { "type": "presence", "id": "contract", "roots": "src/*",
              "whenImporting": "src/db/**", "require": ["contract.md"] },
            { "type": "export-shape", "id": "validated", "roots": "src/**",
              "whenImportingPackages": ["zod"], "forbidDefault": true },
            { "type": "frozen", "id": "plain", "roots": "legacy" }
        ]"#,
        &[
            (
                "src/orders/save.ts",
                "import { pool } from '../db/pool';\nexport default pool;",
            ),
            ("src/orders/deep/read.ts", "export default 1;"),
            (
                "src/reports/build.ts",
                "import { z } from 'zod';\nexport default z;",
            ),
            (
                "src/reports/broken.ts",
                "import x from './missing';\nexport default x;",
            ),
            ("src/db/pool.ts", "export const pool = 1;"),
            ("legacy/a.ts", ""),
            ("package.json", r#"{ "dependencies": { "zod": "3" } }"#),
        ],
    );
    assert_eq!(
        findings(dir.path()),
        [
            "legacy/a.ts is new in a frozen directory (plain)",
            "src/orders misses contract.md (contract)",
            "src/reports/build.ts:2 exports a default (validated)",
        ]
    );
}

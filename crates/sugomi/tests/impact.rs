//! `sugomi impact`: what a move would change, and the move.

use std::path::Path;
use std::process::Command;

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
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
        .output()
        .unwrap();
    assert!(status.status.success(), "{status:?}");
}

fn committed(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = project(files);
    git(dir.path(), &["init", "-q"]);
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "x"]);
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

fn read(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path)).unwrap()
}

const CONFIG: &str = r#"{
    "layers": { "forbid": [{ "id": "domain-is-pure", "from": "src/domain/**", "to": "src/app/**" }] },
    "conventions": { "rules": [{ "type": "frozen", "id": "legacy", "roots": "src/legacy" }] }
}"#;

fn monorepo() -> Vec<(&'static str, &'static str)> {
    vec![
        ("sugomi.json", CONFIG),
        (
            "src/legacy/total.ts",
            "import { round } from './round';\nexport const total = round;\n\
             import { round as r } from '@acme/core/legacy/round';\nimport 'react';",
        ),
        (
            "src/legacy/total.spec.ts",
            "import { total } from './total';\ntest('x', () => total);",
        ),
        ("src/legacy/round.ts", "export const round = 1;"),
        (
            "src/domain/sum.ts",
            "import { total } from '../legacy/total';\nexport const sum = total;",
        ),
        (
            "src/app/page.ts",
            "import { total } from \"@acme/core/legacy/total\";\nexport default total;",
        ),
        (
            "src/app/load.ts",
            "export const load = (name: string) => import(name);",
        ),
        (
            "package.json",
            r#"{ "name": "@acme/core", "exports": { "./*": "./src/*.ts" } }"#,
        ),
    ]
}

#[test]
fn impact_says_what_a_move_would_change() {
    let dir = project(&monorepo());
    let (code, out, err) = run(
        dir.path(),
        &[
            "impact",
            "src/legacy/total.ts",
            "--to",
            "src/app/billing/total.ts",
        ],
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "Moving 2 files:\n\
         \x20 src/legacy/total.spec.ts → src/app/billing/total.spec.ts\n\
         \x20 src/legacy/total.ts → src/app/billing/total.ts\n\
         \n  Rules that would stop applying: legacy\n\
         \n  2 files import it, 1 imports would newly cross a boundary\n\
         \x20   src/domain/sum.ts → src/legacy/total.ts — domain-is-pure\n\
         \n  3 imports would be rewritten, in 3 files.\n\
         \n  1 files import a module named only at runtime, which may be one of these. Check them by hand:\n\
         \x20   src/app/load.ts\n"
    );
    let (_, out, _) = run(
        dir.path(),
        &[
            "impact",
            "src/legacy/total.ts",
            "--to",
            "src/app/billing/total.ts",
            "--json",
        ],
    );
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["newlyCrossing"][0]["rule"], "domain-is-pure");
    assert_eq!(json["unrewritable"], serde_json::Value::Null);
    let rewrites: Vec<(String, String)> = json["rewrites"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["from"].as_str().unwrap().into(),
                r["to"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        rewrites,
        [
            (
                "@acme/core/legacy/total".into(),
                "@acme/core/app/billing/total".into()
            ),
            ("../legacy/total".into(), "../app/billing/total".into()),
            ("./round".into(), "../../legacy/round".into()),
            ("./total".into(), "./total".into()),
        ]
        .into_iter()
        .filter(|(a, b): &(String, String)| a != b)
        .collect::<Vec<_>>()
    );
}

#[test]
fn apply_moves_the_files_and_rewrites_every_import_of_them() {
    let dir = committed(&monorepo());
    let root = dir.path();
    let (code, _, err) = run(
        root,
        &[
            "impact",
            "src/legacy/total.ts",
            "--to",
            "src/app/billing/total.ts",
            "--apply",
        ],
    );
    assert_eq!(code, 2);
    assert!(
        err.contains("1 files import a module named only at runtime"),
        "{err}"
    );
    let (code, out, err) = run(
        root,
        &[
            "impact",
            "src/legacy/total.ts",
            "--to",
            "src/app/billing/total.ts",
            "--apply",
            "--force",
        ],
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "Moved 2 files, rewrote 3 imports in 3 files and removed 0 emptied folders.\n"
    );
    assert_eq!(
        read(root, "src/domain/sum.ts"),
        "import { total } from '../app/billing/total';\nexport const sum = total;"
    );
    assert_eq!(
        read(root, "src/app/page.ts"),
        "import { total } from \"@acme/core/app/billing/total\";\nexport default total;"
    );
    assert_eq!(
        read(root, "src/app/billing/total.ts"),
        "import { round } from '../../legacy/round';\nexport const total = round;\n\
         import { round as r } from '@acme/core/legacy/round';\nimport 'react';"
    );
    assert!(
        read(root, "src/app/billing/total.spec.ts").starts_with("import { total } from './total';")
    );
    assert!(!root.join("src/legacy/total.ts").exists());
}

#[test]
fn apply_moves_a_folder_and_removes_what_it_empties() {
    let dir = committed(&[
        ("src/a/shared/x.ts", "export const x = 1;"),
        (
            "src/b/shared/y.ts",
            "import { x } from '../../a/shared/x';\nexport const y = x;",
        ),
        (
            "src/main.ts",
            "import { y } from './b/shared/y';\nimport {\n  x,\n} from \"./a/shared/x\";",
        ),
    ]);
    let root = dir.path();
    let (code, out, err) = run(
        root,
        &["impact", "src/*/shared", "--to", "../calcs", "--apply"],
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "Moved 2 files, rewrote 3 imports in 2 files and removed 2 emptied folders.\n"
    );
    assert_eq!(
        read(root, "src/b/calcs/y.ts"),
        "import { x } from '../../a/calcs/x';\nexport const y = x;"
    );
    assert_eq!(
        read(root, "src/main.ts"),
        "import { y } from './b/calcs/y';\nimport {\n  x,\n} from \"./a/calcs/x\";"
    );
    assert!(!root.join("src/a/shared").exists());
}

#[test]
fn impact_refuses_what_it_cannot_do_and_changes_nothing() {
    let files = [
        ("src/a.ts", "export const a = 1;"),
        ("src/b.ts", "export const b = 1;"),
        ("src/c.ts", "import { a } from '@pkg';"),
        (
            "tsconfig.json",
            r#"{ "compilerOptions": { "paths": { "@pkg": ["./src/a.ts"] } } }"#,
        ),
    ];
    let dir = project(&files);
    let root = dir.path();
    let refused = |args: &[&str]| {
        let (code, out, err) = run(root, args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        err
    };
    assert_eq!(
        refused(&["impact", "src/a.ts", "--to", "src/b.ts"]),
        "error: src/b.ts exists already\n"
    );
    assert_eq!(
        refused(&["impact", "src/a.ts", "--to", "lib/a.ts", "--apply"]),
        "error: cannot rewrite `@pkg` in src/c.ts:1, so nothing moved\n"
    );
    assert_eq!(
        refused(&["impact", "src/b.ts", "--to", "lib/b.ts", "--apply"]),
        "error: --apply moves files with git, and this is no git repository\n"
    );
    git(root, &["init", "-q"]);
    assert!(
        refused(&["impact", "src/b.ts", "--to", "lib/b.ts", "--apply"])
            .starts_with("error: the working tree has changes")
    );
    let (_, out, _) = run(root, &["impact", "src/a.ts", "--to", "lib/a.ts"]);
    assert!(
        out.contains("The imports cannot all be rewritten: cannot rewrite `@pkg` in src/c.ts:1."),
        "{out}"
    );
    let (_, out, _) = run(root, &["impact", "src/a.ts", "--to", "lib/a.ts", "--json"]);
    assert!(
        out.contains("\"unrewritable\":\"cannot rewrite `@pkg` in src/c.ts:1\""),
        "{out}"
    );
    let (_, out, _) = run(root, &["impact", "src/b.ts", "--to", "lib/b.ts"]);
    assert_eq!(
        out,
        "Moving `src/b.ts` to `lib/b.ts`:\n\n  No file imports it.\n\n  0 imports would be rewritten, in 0 files.\n"
    );
    for usage in [
        &["impact"][..],
        &["impact", "a"],
        &["impact", "a", "b", "--to", "c"],
        &["impact", "a", "--to"],
        &["impact", "a", "--to", "b", "--force"],
        &["impact", "a", "--to", "b", "--x"],
    ] {
        assert_eq!(
            run(root, usage),
            (2, String::new(), format!("{}\n", sugomi::impact::USAGE)),
            "{usage:?}"
        );
    }
    assert!(run(root, &["impact", "--help"]).1.contains("--apply"));
    std::fs::write(root.join("sugomi.json"), "{").unwrap();
    assert!(
        refused(&["impact", "src/b.ts", "--to", "lib/b.ts"])
            .starts_with("error: invalid sugomi.json")
    );
}

#[test]
fn a_file_landing_on_another_is_refused() {
    let dir = project(&[("a/x.ts", ""), ("b/x.ts", "")]);
    let (code, _, err) = run(dir.path(), &["impact", "*", "--to", "c"]);
    assert_eq!(
        (code, err.as_str()),
        (2, "error: a/x.ts and b/x.ts would both land on c/x.ts\n")
    );
}

#[test]
fn a_specifier_written_with_an_escape_is_refused_and_rules_that_start_are_said() {
    let dir = committed(&[
        ("sugomi.json", CONFIG),
        ("src/a.ts", "export const a = 1;"),
        ("src/b.ts", "import { a } from './\\u0061';"),
    ]);
    let root = dir.path();
    let (code, _, err) = run(root, &["impact", "src/a.ts", "--to", "lib/a.ts", "--apply"]);
    assert_eq!(
        (code, err.as_str()),
        (
            2,
            "error: cannot find `./a` as written in src/b.ts:1, so nothing moved\n"
        )
    );
    assert!(root.join("src/a.ts").exists());
    let (_, out, _) = run(root, &["impact", "src/a.ts", "--to", "src/legacy/a.ts"]);
    assert!(
        out.contains("\n  Rules that would start applying: legacy\n"),
        "{out}"
    );
}

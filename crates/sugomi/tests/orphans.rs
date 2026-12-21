//! `sugomi orphans`: where the importers of each folder come from.

use std::path::Path;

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

fn entities() -> tempfile::TempDir {
    project(&[
        (
            "sugomi.json",
            r#"{ "conventions": { "rules": [{ "type": "presence", "roots": "src/*", "require": [] }] } }"#,
        ),
        // Used only by another entity: drawn elsewhere.
        ("src/order/shared/calc.ts", "export const calc = 1;"),
        (
            "src/order/shared/calc.spec.ts",
            "import { calc } from './calc';",
        ),
        (
            "src/invoice/total.ts",
            "import { calc } from '../order/shared/calc';\nimport { tax } from './private/tax';",
        ),
        // Used only inside its entity.
        ("src/invoice/private/tax.ts", "export const tax = 1;"),
        // Used from both.
        ("src/user/name.ts", "export const name = 1;"),
        ("src/user/greet.ts", "import { name } from './name';"),
        (
            "src/invoice/owner.ts",
            "import { name } from '../user/name';\nimport { mock } from '../user/mocks/user';",
        ),
        // Imported by another file's spec of its own module only, and by nothing.
        ("src/user/mocks/user.ts", "export const mock = 1;"),
        ("src/user/mocks/fake.ts", "export const fake = 1;"),
        (
            "src/user/greet.spec.ts",
            "import { fake } from './mocks/fake';",
        ),
        ("src/dead/gone.ts", "export const gone = 1;"),
    ])
}

#[test]
fn orphans_says_where_the_importers_of_each_folder_come_from() {
    let dir = entities();
    let (code, out, err) = run(dir.path(), &["orphans"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "src/dead  1 files  inside-only 0  outside-only 0  both 0  specs-only 0  nobody 1\n\
         \x20 → nothing imports any of it\n\
         src/invoice  2 files  inside-only 0  outside-only 0  both 0  specs-only 0  nobody 2\n\
         \x20 → nothing imports any of it\n\
         src/invoice/private  1 files  inside-only 1  outside-only 0  both 0  specs-only 0  nobody 0\n\
         \x20 → only used from inside its module: it could be private\n\
         src/order/shared  1 files  inside-only 0  outside-only 1  both 0  specs-only 0  nobody 0\n\
         \x20 → only used from outside its module: the boundary is drawn elsewhere\n\
         src/user  2 files  inside-only 0  outside-only 0  both 1  specs-only 0  nobody 1\n\
         src/user/mocks  2 files  inside-only 0  outside-only 1  both 0  specs-only 1  nobody 0\n\
         \n\
         Imported by nobody, or only through a dynamic import:\n\
         \x20 src/dead/gone.ts\n\
         \x20 src/invoice/owner.ts\n\
         \x20 src/invoice/total.ts\n\
         \x20 src/user/greet.ts\n"
    );
}

#[test]
fn a_mock_used_by_a_spec_of_its_module_gets_no_verdict_of_being_drawn_elsewhere() {
    let dir = project(&[
        ("src/a/mocks/m.ts", "export const m = 1;"),
        ("src/a/x.spec.ts", "import { m } from './mocks/m';"),
        ("src/b/y.ts", "import { m } from '../a/mocks/m';"),
    ]);
    std::fs::write(
        dir.path().join("sugomi.json"),
        r#"{ "layers": { "order": ["src/b", "src/a"] } }"#,
    )
    .unwrap();
    let (_, out, _) = run(dir.path(), &["orphans", "src/a/**", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["files"][0]["importedBy"], "outside-only");
    assert_eq!(json["folders"][0]["verdict"], serde_json::Value::Null);
    let (_, out, _) = run(dir.path(), &["orphans", "src/a/**", "--by-file"]);
    assert!(!out.contains("specs-only"), "{out}");
    let (_, out, _) = run(dir.path(), &["orphans", "src/a/**"]);
    assert_eq!(
        out,
        "src/a/mocks  1 files  inside-only 0  outside-only 1  both 0  specs-only 0  nobody 0\n"
    );
}

#[test]
fn orphans_filters_by_glob_and_lists_by_file_or_as_json() {
    let dir = entities();
    let root = dir.path();
    let (_, out, _) = run(root, &["orphans", "src/user", "--by-file"]);
    assert_eq!(
        out,
        "src/user/greet.ts  nobody  (module src/user)\nsrc/user/name.ts  both  (module src/user)\n"
    );
    let (_, out, _) = run(root, &["orphans", "src/order/**", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["folders"][0]["outsideOnly"], 1);
    assert_eq!(json["files"][0]["importedBy"], "outside-only");
    let bare = project(&[("a.ts", ""), ("b.ts", "import './a';")]);
    let (_, out, _) = run(bare.path(), &["orphans", "--by-file"]);
    assert_eq!(
        out,
        "a.ts  inside-only  (module .)\nb.ts  nobody  (module .)\n"
    );
}

#[test]
fn orphans_refuses_what_it_does_not_understand() {
    let dir = entities();
    let root = dir.path();
    for usage in [&["orphans", "--x"][..], &["orphans", "a", "b"]] {
        assert_eq!(
            run(root, usage),
            (2, String::new(), format!("{}\n", sugomi::orphans::USAGE))
        );
    }
    assert!(run(root, &["orphans", "--help"]).1.contains("--by-file"));
    assert_eq!(run(root, &["orphans", "src/["]).0, 2);
    std::fs::write(root.join("sugomi.json"), "{").unwrap();
    assert!(
        run(root, &["orphans"])
            .2
            .starts_with("error: invalid sugomi.json")
    );
}

#[test]
fn a_file_only_specs_of_others_import_is_specs_only() {
    let dir = project(&[
        ("src/mocks/m.ts", ""),
        ("src/x.spec.ts", "import './mocks/m';"),
    ]);
    let (_, out, _) = run(dir.path(), &["orphans", "--by-file"]);
    assert_eq!(out, "src/mocks/m.ts  specs-only  (module .)\n");
}

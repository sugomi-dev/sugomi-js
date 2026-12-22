//! `sugomi licenses`: the licenses of the dependencies that sugomi.json forbids, or does not allow.

use std::path::Path;

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// An installed package `name`, whose package.json has `fields` besides its name and version.
fn package(root: &Path, name: &str, fields: &str) {
    let fields = match fields {
        "" => String::new(),
        fields => format!(", {fields}"),
    };
    let text = format!(r#"{{ "name": "{name}", "version": "1.0.0"{fields} }}"#);
    write(root, &format!("node_modules/{name}/package.json"), &text);
}

/// The exit code, standard output and standard error of `sugomi <args>` in `root`.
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

/// A project in `app/` of a folder whose own node_modules holds one of its packages, as a
/// workspace's root does: Node finds a package in the node_modules of any folder above.
fn project(licenses: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("app");
    write(
        &app,
        "package.json",
        r#"{
            "dependencies": {
                "mit": "1", "gpl": "1", "either": "1", "both": "1", "unlicensed": "1",
                "legacy": "1", "object": "1", "nested": "1", "exception": "1", "apache": "1",
                "ignored-gpl": "1", "absent": "1", "@acme/ui": "1", "hoisted": "1", "broken": "1"
            },
            "devDependencies": { "dev-gpl": "1" }
        }"#,
    );
    write(
        &app,
        "sugomi.json",
        &format!(r#"{{ "licenses": {licenses} }}"#),
    );
    package(&app, "mit", r#""license": "MIT""#);
    package(&app, "gpl", r#""license": "GPL-3.0-only""#);
    package(&app, "either", r#""license": "MIT OR GPL-3.0-only""#);
    package(&app, "both", r#""license": "MIT AND GPL-3.0-only""#);
    package(&app, "unlicensed", "");
    package(
        &app,
        "legacy",
        r#""licenses": [{ "type": "GPL-2.0" }, { "type": "BSD-3-Clause" }]"#,
    );
    package(&app, "object", r#""license": { "type": "ISC" }"#);
    package(
        &app,
        "nested",
        r#""license": "(MIT OR Apache-2.0) AND ISC""#,
    );
    package(
        &app,
        "exception",
        r#""license": "GPL-2.0 WITH Classpath-exception-2.0""#,
    );
    package(&app, "apache", r#""license": "apache-2.0""#);
    package(&app, "ignored-gpl", r#""license": "GPL-3.0-only""#);
    package(&app, "@acme/ui", r#""license": "MIT""#);
    package(&app, "dev-gpl", r#""license": "GPL-3.0-only""#);
    package(dir.path(), "hoisted", r#""license": "AGPL-3.0""#);
    write(&app, "node_modules/broken/package.json", "{");
    dir
}

const RULES: &str = r#"{
    "forbid": ["GPL-*", "AGPL-*"],
    "allow": ["MIT", "ISC", "Apache-2.0"],
    "ignore": ["ignored-*"]
}"#;

#[test]
fn a_dependency_whose_license_is_forbidden_or_not_allowed_is_reported() {
    let dir = project(RULES);
    let (code, out, err) = run(&dir.path().join("app"), &["licenses"]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert_eq!(
        out,
        "warning: node_modules/absent absent is not installed: install the dependencies to \
         check its license (licenses-not-installed)\n\
         node_modules/both both@1.0.0 is licensed MIT AND GPL-3.0-only, which licenses.forbid \
         refuses (licenses-forbid)\n\
         warning: node_modules/broken broken is not installed: install the dependencies to \
         check its license (licenses-not-installed)\n\
         node_modules/exception exception@1.0.0 is licensed GPL-2.0 WITH \
         Classpath-exception-2.0, which licenses.forbid refuses (licenses-forbid)\n\
         node_modules/gpl gpl@1.0.0 is licensed GPL-3.0-only, which licenses.forbid refuses \
         (licenses-forbid)\n\
         node_modules/hoisted hoisted@1.0.0 is licensed AGPL-3.0, which licenses.forbid \
         refuses (licenses-forbid)\n\
         node_modules/legacy legacy@1.0.0 is licensed GPL-2.0 OR BSD-3-Clause, which licenses.allow \
         leaves out (licenses-allow)\n\
         node_modules/unlicensed unlicensed@1.0.0 declares no license, and licenses.allow \
         names the ones a dependency may have (licenses-allow)\n\
         \nerrors: 6, warnings: 2\n"
    );
}

#[test]
fn development_dependencies_are_checked_when_include_dev_says_so() {
    let dir = project(r#"{ "forbid": ["GPL-*"], "includeDev": true }"#);
    let (code, out, _) = run(&dir.path().join("app"), &["licenses", "--level", "error"]);
    assert_eq!(code, 1);
    assert!(out.contains("node_modules/dev-gpl dev-gpl@1.0.0"), "{out}");
    // Without allow, a dependency with no license or one forbid does not name passes.
    assert!(
        !out.contains("unlicensed") && !out.contains("hoisted"),
        "{out}"
    );
    assert!(
        !out.contains("node_modules/legacy"),
        "GPL-2.0 OR BSD-3-Clause: {out}"
    );
}

#[test]
fn list_prints_the_license_of_every_dependency() {
    let dir = project(RULES);
    let (code, out, err) = run(&dir.path().join("app"), &["licenses", "--list"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "@acme/ui@1.0.0     MIT\n\
         absent             not installed\n\
         apache@1.0.0       apache-2.0\n\
         both@1.0.0         MIT AND GPL-3.0-only\n\
         broken             not installed\n\
         either@1.0.0       MIT OR GPL-3.0-only\n\
         exception@1.0.0    GPL-2.0 WITH Classpath-exception-2.0\n\
         gpl@1.0.0          GPL-3.0-only\n\
         hoisted@1.0.0      AGPL-3.0\n\
         ignored-gpl@1.0.0  GPL-3.0-only\n\
         legacy@1.0.0       GPL-2.0 OR BSD-3-Clause\n\
         mit@1.0.0          MIT\n\
         nested@1.0.0       (MIT OR Apache-2.0) AND ISC\n\
         object@1.0.0       ISC\n\
         unlicensed@1.0.0   none\n"
    );
    let (_, json, _) = run(&dir.path().join("app"), &["licenses", "--list", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        json["dependencies"][0],
        serde_json::json!({ "name": "@acme/ui", "version": "1.0.0", "license": "MIT" })
    );
    assert_eq!(
        json["dependencies"][1],
        serde_json::json!({ "name": "absent", "version": null, "license": null })
    );
}

#[test]
fn the_findings_take_the_flags_of_every_report() {
    let dir = project(r#"{ "forbid": ["AGPL-*"] }"#);
    let app = dir.path().join("app");
    let (code, out, _) = run(&app, &["licenses", "--json"]);
    assert_eq!(code, 1);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["findings"][2]["rule"], "licenses-forbid");
    assert_eq!(json["findings"][2]["file"], "node_modules/hoisted");
    let (_, out, _) = run(&app, &["licenses", "--github", "--level", "error"]);
    assert!(
        out.starts_with("::error file=node_modules/hoisted,title=licenses-forbid::"),
        "{out}"
    );
}

#[test]
fn without_a_licenses_section_only_what_is_not_installed_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "package.json",
        r#"{ "dependencies": { "a": "1" } }"#,
    );
    package(dir.path(), "a", r#""license": "GPL-3.0""#);
    assert_eq!(
        run(dir.path(), &["licenses"]),
        (0, "No findings.\n".into(), String::new())
    );
    write(dir.path(), "sugomi.json", r#"{ "env": {} }"#);
    assert_eq!(run(dir.path(), &["licenses"]).0, 0);
    write(dir.path(), "package.json", "{}");
    assert_eq!(run(dir.path(), &["licenses"]).0, 0);
}

#[test]
fn errors_usage_and_help() {
    let dir = tempfile::tempdir().unwrap();
    let (code, _, err) = run(dir.path(), &["licenses"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("error: ") && err.contains("package.json"),
        "{err}"
    );
    write(dir.path(), "package.json", "[");
    let (code, _, err) = run(dir.path(), &["licenses"]);
    assert_eq!(code, 2);
    assert!(err.contains("invalid package.json"), "{err}");
    write(dir.path(), "package.json", "{}");
    for (config, error) in [
        (r#"{ "nope": [] }"#, "unknown field `nope`"),
        (r#"{ "forbid": ["GPL-["] }"#, "invalid glob `GPL-[`"),
        (r#"{ "ignore": ["a["] }"#, "invalid glob `a[`"),
        (r#"{ "allow": ["M["] }"#, "invalid glob `M[`"),
    ] {
        write(
            dir.path(),
            "sugomi.json",
            &format!(r#"{{ "licenses": {config} }}"#),
        );
        let (code, _, err) = run(dir.path(), &["licenses"]);
        assert_eq!(code, 2, "{config}");
        assert!(
            err.starts_with("error: invalid sugomi.json: licenses: "),
            "{err}"
        );
        assert!(err.contains(error), "{config}: {err}");
    }
    write(dir.path(), "sugomi.json", "[");
    let (code, _, err) = run(dir.path(), &["licenses"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: invalid sugomi.json"), "{err}");
    for args in [
        &["licenses", "--nope"][..],
        &["licenses", "--list", "--github"],
    ] {
        let (code, out, err) = run(dir.path(), args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        assert!(err.starts_with("usage: sugomi licenses"), "{err}");
    }
    let (code, out, _) = run(dir.path(), &["licenses", "--help"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("\"licenses\": {") && out.contains("usage: sugomi licenses"),
        "{out}"
    );
}

#[test]
fn the_dependencies_of_each_workspace_are_checked_where_node_finds_them() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "package.json",
        r#"{ "workspaces": ["packages/*"], "dependencies": { "mit": "1" } }"#,
    );
    write(
        root,
        "sugomi.json",
        r#"{ "licenses": { "forbid": ["GPL-*"] } }"#,
    );
    write(
        root,
        "packages/a/package.json",
        r#"{ "name": "a", "dependencies": { "gpl": "1", "mit": "1" } }"#,
    );
    write(
        root,
        "packages/b/package.json",
        r#"{ "name": "b", "dependencies": { "gpl": "2" } }"#,
    );
    package(root, "mit", r#""license": "MIT""#);
    package(
        &root.join("packages/a"),
        "gpl",
        r#""license": "GPL-3.0-only""#,
    );
    write(
        root,
        "packages/b/node_modules/gpl/package.json",
        r#"{ "name": "gpl", "version": "2.0.0", "license": "GPL-2.0-only" }"#,
    );
    let (code, out, err) = run(root, &["licenses"]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert_eq!(
        out,
        "packages/a/node_modules/gpl gpl@1.0.0 is licensed GPL-3.0-only, which licenses.forbid \
         refuses (licenses-forbid)\n\
         packages/b/node_modules/gpl gpl@2.0.0 is licensed GPL-2.0-only, which licenses.forbid \
         refuses (licenses-forbid)\n\
         \nerrors: 2, warnings: 0\n"
    );
    // mit, declared by the root and by a, is one row: Node finds the same package for both.
    let (_, list, _) = run(root, &["licenses", "--list"]);
    assert_eq!(
        list,
        "gpl@1.0.0  GPL-3.0-only\ngpl@2.0.0  GPL-2.0-only\nmit@1.0.0  MIT\n"
    );
}

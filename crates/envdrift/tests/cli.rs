//! `envdrift` run against the projects in `tests/fixtures/`, one per kind of project.

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// The exit code, standard output and standard error of `envdrift <args>` in `root`.
fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = envdrift::cli::run(&args, root, false, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn a_commonjs_api_has_missing_orphan_and_unresolvable_variables() {
    let (code, out, err) = run(&fixture("commonjs-api"), &[]);
    assert_eq!(
        out,
        "\
Missing from .env.example: read by the code, not documented
  DB_POOL_SIZE    src/db.js:3:23
  SMTP_PASS       src/mailer.js:7:38
  SMTP_USER       src/mailer.js:7:17

Orphans in .env.example: documented, read by nothing
  SENTRY_DSN      .env.example:13
  LEGACY_API_KEY  .env.example:16

Unresolvable: a name only known at runtime
  src/features.js:2:10  process.env[`FEATURE_${name}`]

3 missing, 2 orphans, 1 unresolvable
"
    );
    assert_eq!(err, "");
    assert_eq!(code, 1);
}

#[test]
fn github_annotations_point_at_the_reads_and_the_example() {
    let (code, out, _) = run(&fixture("commonjs-api"), &["--github"]);
    assert!(out.starts_with(
        "::error file=src/db.js,line=3,col=23,title=missing variable::DB_POOL_SIZE is read here \
         but .env.example does not document it\n"
    ));
    assert!(out.contains(
        "::warning file=.env.example,line=16,title=orphan variable::LEGACY_API_KEY is \
         documented but nothing reads it\n"
    ));
    assert!(out.ends_with("3 missing, 2 orphans, 1 unresolvable\n"));
    assert_eq!(code, 1);
}

#[test]
fn json_is_the_same_drift_for_machines() {
    let (code, out, _) = run(&fixture("commonjs-api"), &["--json"]);
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["examples"][0]["example"], ".env.example");
    let missing: Vec<&str> = value["examples"][0]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|variable| variable["name"].as_str().unwrap())
        .collect();
    assert_eq!(missing, ["DB_POOL_SIZE", "SMTP_PASS", "SMTP_USER"]);
    assert_eq!(value["examples"][0]["orphans"][1]["name"], "LEGACY_API_KEY");
    assert_eq!(code, 1);
}

#[test]
fn a_vite_app_with_an_esm_server_has_no_drift() {
    let (code, out, err) = run(&fixture("esm-vite"), &[]);
    assert_eq!(
        out,
        "No drift: the 3 variables of .env.example are the ones the code reads.\n"
    );
    assert_eq!(err, "");
    assert_eq!(code, 0);
}

#[test]
fn aliases_shadowing_writes_and_ignored_files_are_handled_and_a_broken_file_is_skipped() {
    let (code, out, err) = run(&fixture("edge-cases"), &[]);
    assert_eq!(
        out,
        "No drift: the 2 variables of .env.sample are the ones the code reads.\n"
    );
    assert!(
        err.starts_with("sugomi env: skipped src/broken.js, which does not parse: "),
        "{err}"
    );
    assert_eq!(code, 0);
}

#[test]
fn a_schema_that_validates_process_env_as_a_whole_uses_the_names_it_lists() {
    let (code, out, _) = run(&fixture("zod-schema"), &[]);
    assert_eq!(
        out,
        "\
Orphans in .env.example: documented, read by nothing
  OLD_FLAG  .env.example:4

1 orphan
"
    );
    assert_eq!(code, 1);
}

#[test]
fn each_file_is_held_to_the_closest_example_above_it() {
    let (code, out, _) = run(&fixture("monorepo"), &[]);
    assert_eq!(
        out,
        "\
Missing from .env.example: read by the code, not documented
  API_PORT  apps/api/src/index.js:2:14

Missing from apps/web/.env.example: read by the code, not documented
  VITE_TITLE   apps/web/src/main.ts:1:38

Orphans in apps/web/.env.example: documented, read by nothing
  VITE_UNUSED  apps/web/.env.example:2

2 missing, 1 orphan
"
    );
    assert_eq!(code, 1);
    let (_, out, _) = run(&fixture("monorepo"), &["--json"]);
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["examples"][1]["example"], "apps/web/.env.example");
    assert_eq!(value["examples"][1]["orphans"][0]["name"], "VITE_UNUSED");
}

#[test]
fn example_holds_every_file_to_one_example() {
    let (code, out, _) = run(&fixture("monorepo"), &["--example", ".env.example"]);
    assert!(
        out.contains("  VITE_API_URL  apps/web/src/main.ts:1:7\n"),
        "{out}"
    );
    assert!(!out.contains("apps/web/.env.example"), "{out}");
    assert_eq!(code, 1);
}

#[test]
fn another_example_file_is_named_with_example() {
    let (code, out, _) = run(&fixture("edge-cases"), &["--example", "package.json"]);
    assert!(out.contains("Missing from package.json"), "{out}");
    assert_eq!(code, 1);
}

#[test]
fn without_an_example_it_says_where_it_looked() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("index.js"), "process.env.A;").unwrap();
    let (code, out, err) = run(dir.path(), &[]);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "sugomi env: no example of the environment here: looked for .env.example, .env.sample \
         and .env.template; name another with --example <file>\n"
    );
    assert_eq!(code, 2);
    let (code, _, err) = run(dir.path(), &["--example", "config/.env.example"]);
    assert!(
        err.starts_with("sugomi env: cannot read config/.env.example: "),
        "{err}"
    );
    assert_eq!(code, 2);
}

#[test]
fn a_wrong_argument_prints_the_usage() {
    for args in [
        &["--nope"][..],
        &["--example"],
        &["--json", "--github"],
        &["--version"],
    ] {
        let (code, out, err) = run(&fixture("esm-vite"), args);
        assert_eq!(out, "");
        assert_eq!(err, format!("{}\n", envdrift::cli::USAGE));
        assert_eq!(code, 2);
    }
}

#[test]
fn help() {
    let (code, out, _) = run(&fixture("esm-vite"), &["--help"]);
    assert!(out.starts_with("sugomi env finds"), "{out}");
    assert!(out.contains(envdrift::cli::USAGE));
    assert!(envdrift::cli::USAGE.starts_with("usage: sugomi env "));
    assert_eq!(code, 0);
}

#[test]
fn the_binary_runs_in_the_current_directory() {
    let output = Command::new(env!("CARGO_BIN_EXE_envdrift"))
        .current_dir(fixture("commonjs-api"))
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(out.starts_with("Missing from .env.example"), "{out}");
    assert!(!out.contains('\x1b'));
    assert_eq!(output.status.code(), Some(1));
}

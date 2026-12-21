//! `prunr check` run against the projects in `tests/fixtures/`, one per behavior.

use std::path::Path;
use std::process::Command;

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn prunr(fixture: &str, args: &[&str]) -> Run {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_prunr"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    Run {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

fn check(fixture: &str) -> Run {
    prunr(fixture, &["check"])
}

#[test]
fn rules_turn_findings_off_or_change_their_severity_and_ignored_files_are_not_reported() {
    let run = check("rules-and-ignore");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         src/a.js: unusedA\n\
         circular-import       src/a.js -> src/b.js -> src/a.js (warning)\n\
         unresolved-require    src/index.js: require(process.env.PLUGIN)\n\
         \nerrors: 2, warnings: 1\n"
    );
}

#[test]
fn include_and_exclude_pick_the_kinds_of_findings() {
    let run = prunr(
        "rules-and-ignore",
        &["check", "--include", "unused-export,circular-import"],
    );
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         src/a.js: unusedA\n\
         circular-import       src/a.js -> src/b.js -> src/a.js (warning)\n\
         \nerrors: 1, warnings: 1\n"
    );
    let run = prunr(
        "rules-and-ignore",
        &["check", "--exclude", "unused-export,unresolved-require"],
    );
    assert_eq!(run.code, 0);
    assert_eq!(
        run.stdout,
        "circular-import       src/a.js -> src/b.js -> src/a.js (warning)\n\nerrors: 0, warnings: 1\n"
    );
    let run = prunr(
        "rules-and-ignore",
        &["check", "--include", "unused-exports"],
    );
    assert_eq!(run.code, 2);
    assert_eq!(
        run.stderr,
        "error: unknown kind of finding `unused-exports`\n"
    );
}

#[test]
fn an_unused_type_or_interface_is_an_unused_type() {
    let run = check("unused-types");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         src/lib.ts: dead\n\
         unused-type           src/lib.ts: Dead\n\
         unused-type           src/lib.ts: Shape\n\
         \nerrors: 3, warnings: 0\n"
    );
}

#[test]
fn lsp_serves_an_editor_on_stdio_until_it_exits() {
    use std::io::Write;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/require-static");
    let mut child = Command::new(env!("CARGO_BIN_EXE_prunr"))
        .arg("lsp")
        .current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for message in [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#,
        r#"{"jsonrpc":"2.0","method":"exit"}"#,
    ] {
        write!(stdin, "Content-Length: {}\r\n\r\n{message}", message.len()).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(r#""textDocumentSync""#), "{stdout}");
    assert!(
        stdout.contains("textDocument/publishDiagnostics"),
        "{stdout}"
    );
    assert!(stdout.contains("lib/unused.js"), "{stdout}");
}

#[test]
fn a_pnpm_catalog_entry_no_package_json_names_is_unused() {
    let run = check("pnpm-catalog");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-catalog-entry  lodash\n\
         unused-catalog-entry  react (catalog legacy)\n\
         \nerrors: 2, warnings: 0\n"
    );
    let run = prunr("pnpm-catalog", &["check", "--github"]);
    assert!(
        run.stdout
            .contains("::error file=pnpm-workspace.yaml,line=6,title=unused-catalog-entry::lodash"),
        "{}",
        run.stdout
    );
}

#[test]
fn exports_used_only_in_their_file_are_reported_when_the_config_asks_and_never_fixed() {
    let run = check("exports-used-in-file");
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "unused-export         src/lib.mjs: local\n\nerrors: 1, warnings: 0\n"
    );
    let dir = copy_tree("exports-used-in-file");
    let run = run_in(dir.path(), &["fix"]);
    assert_eq!(
        run.stdout,
        "unused-export         src/lib.mjs: local\n\nerrors: 1, warnings: 0\n"
    );
    assert_eq!(
        read(dir.path(), "src/lib.mjs"),
        "export const used = 1;\nexport const local = 2;\nconsole.log(local);\n"
    );
}

#[test]
fn production_code_that_imports_an_optional_peer_dependency_is_warned() {
    let run = check("optional-peers");
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "optional-peer-import  src/index.js: pg, an optional peer dependency (warning)\n\
         \nerrors: 0, warnings: 1\n"
    );
}

#[test]
fn the_declaration_files_a_published_package_points_to_are_entries() {
    let run = check("published-declarations");
    assert_eq!(run.stdout, "No findings.\n");
    assert_eq!(run.code, 0);
}

#[test]
fn a_workspace_has_its_own_entries_ignored_files_and_ignored_dependencies() {
    let run = check("workspace-config");
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "unused-file           packages/a/src/dead.js\n\
         unused-dependency     chalk (packages/a)\n\
         unused-dependency     left-pad (packages/b)\n\
         \nerrors: 3, warnings: 0\n"
    );
    let dir = copy_tree("workspace-config");
    std::fs::write(
        dir.path().join("prunr.json"),
        r#"{ "entries": { "production": [] }, "workspaces": { "packages/c": {} } }"#,
    )
    .unwrap();
    let run = run_in(dir.path(), &["check"]);
    assert_eq!(run.code, 2);
    assert_eq!(
        run.stderr,
        "error: unknown workspace `packages/c` in prunr.json\n"
    );
}

#[test]
fn a_file_no_entry_reaches_is_unused() {
    let run = check("require-static");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           lib/unused.js\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn a_destructured_require_uses_only_its_properties() {
    let run = check("destructuring");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         math.js: sub\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn a_namespace_require_uses_only_the_members_it_reads() {
    let run = check("namespace");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         math.js: sub\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn a_literal_key_or_a_test_of_a_namespace_uses_only_what_it_names() {
    let run = check("namespace-literal-keys");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         math.js: sub\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn an_export_only_a_namespace_keeps_alive_is_reported_only_when_asked() {
    let run = check("namespace-exports");
    assert_eq!((run.code, run.stdout.as_str()), (0, "No findings.\n"));
    let expected = "namespace-export      src/lib.js: alsoOnlyThroughTheNamespace\n\
                    namespace-export      src/lib.js: onlyThroughTheNamespace\n";
    let run = prunr(
        "namespace-exports",
        &["check", "--include", "namespace-export"],
    );
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, format!("{expected}\nerrors: 2, warnings: 0\n"));
    let run = prunr("namespace-exports-as-warnings", &["check"]);
    assert_eq!(run.code, 0);
    assert_eq!(
        run.stdout,
        "namespace-export      src/lib.js: unused (warning)\n\nerrors: 0, warnings: 1\n"
    );
}

#[test]
fn a_negated_pattern_leaves_files_out_of_the_entries_or_the_ignored_files() {
    let run = check("negated-entries");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/gen/schema.js\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn test_support_code_is_reported_only_when_no_test_uses_it() {
    let run = check("test-support");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/helper.js (only tests use it)\n\
         unused-file           src/orphan.in-memory.js\n\
         unused-file           src/shared.js (only tests use it)\n\
         unused-export         src/user.in-memory.js: stale\n\
         unused-export         src/user.js: resetForTests (only tests use it)\n\
         \nerrors: 5, warnings: 0\n"
    );
}

#[test]
fn a_plugin_reads_the_config_files_and_entries_its_options_name() {
    let run = check("plugin-options");
    assert_eq!((run.code, run.stdout.as_str()), (0, "No findings.\n"));
}

#[test]
fn property_assignments_are_exports() {
    let run = check("exports-assignment");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         math.js: sub\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn a_property_of_a_default_export_is_an_export() {
    let run = check("default-export");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         greet.js: default.shout\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn an_unused_static_method_is_an_unused_export() {
    let run = check("class-static");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         invoice.js: Invoice.legacyTotal\n\
         unused-export         invoice.js: Invoice.unusedHelper\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn an_enum_member_nothing_reads_is_unused() {
    let run = check("enum-members");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-enum-member    enums.ts: Color.Blue\n\
         \n\
         errors: 1, warnings: 0\n"
    );
}

#[test]
fn a_class_method_no_file_calls_is_unused() {
    let run = check("class-members");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-class-member   cart.ts: Cart.legacyTotal\n\
         unused-ignore         cart.ts:16: ignores nothing\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn the_class_methods_of_a_published_package_are_its_interface() {
    let run = check("class-members-published");
    assert_eq!(run.stdout, "No findings.\n");
}

#[test]
fn two_exports_of_the_same_binding_are_duplicates() {
    let run = check("duplicate-exports");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "duplicate-export      dates.js: format, formatDate\n\
         \n\
         errors: 1, warnings: 0\n"
    );
    let run = prunr("duplicate-exports", &["check", "--github"]);
    assert!(
        run.stdout.contains(
            "::error file=dates.js,line=4,title=duplicate-export::dates.js: format, formatDate\n"
        ),
        "{}",
        run.stdout
    );
}

#[test]
fn a_script_binary_from_an_undeclared_package_is_missing() {
    let run = check("missing-binaries");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "missing-binary        lint: eslint, from eslint, which package.json does not declare\n\
         missing-binary        tool: scoped-tool, from @scope/tool, which package.json does not declare\n\
         \n\
         errors: 2, warnings: 0\n"
    );
    let run = prunr("missing-binaries", &["check", "--github"]);
    assert!(
        run.stdout
            .contains("::error file=package.json,line=6,title=missing-binary::"),
        "{}",
        run.stdout
    );
    let run = prunr("missing-binaries", &["check", "--production"]);
    assert_eq!(run.stdout, "No findings.\n");
}

#[test]
fn the_paths_written_in_a_config_built_at_runtime_are_edges() {
    let run = check("config-paths");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/kit/orphan.ts\n\
         \n\
         errors: 1, warnings: 0\n"
    );
}

#[test]
fn a_file_a_config_names_through_its_package_is_an_edge_and_uses_the_package() {
    let run = check("config-package-paths");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/kit/orphan.ts\n\
         unused-file           vitest.suites.ts (only tests use it)\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn a_plugin_can_be_turned_off_or_on_in_the_config() {
    let run = check("toggle-plugins");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           index.test.js\n\
         unused-dependency     jest\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn a_package_another_library_loads_by_name_is_used() {
    let run = check("packages-loaded-by-name");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     left-pad\n\
         \n\
         errors: 1, warnings: 0\n"
    );
}

#[test]
fn a_require_that_cannot_be_followed_is_a_warning() {
    let run = check("unresolved-require");
    assert_eq!(run.code, 0, "warnings do not fail the check");
    assert_eq!(
        run.stdout,
        "unresolved-require    index.js: ./missing (warning)\n\
         unresolved-require    index.js: require(name) (warning)\n\
         \n\
         errors: 0, warnings: 2\n"
    );
}

#[test]
fn dependencies_are_compared_with_package_json() {
    let run = check("dependencies");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     jest\n\
         unused-dependency     left-pad\n\
         missing-dependency    index.js: axios\n\
         \n\
         errors: 3, warnings: 0\n"
    );
}

#[test]
fn a_cycle_is_reported_once_from_its_first_file() {
    let run = check("circular");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "circular-import       a.js -> b.js -> c.js -> a.js\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn a_clean_project_passes() {
    let run = check("clean");
    assert_eq!(run.code, 0);
    assert_eq!(run.stdout, "No findings.\n");
}

#[test]
fn the_example_reports_every_kind_of_finding() {
    let run = check("example");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/legacy-report.js\n\
         unused-export         src/invoices.js: cancelInvoice\n\
         unused-export         src/money.js: Money.fromCents\n\
         unused-export         src/money.js: Money.invoiceFor\n\
         unused-dependency     left-pad\n\
         missing-dependency    src/index.js: dotenv\n\
         circular-import       src/invoices.js -> src/money.js -> src/invoices.js\n\
         unresolved-require    src/index.js: require(process.env.PLUGIN) (warning)\n\
         \n\
         errors: 7, warnings: 1\n"
    );
}

#[test]
fn json_output_is_for_machines() {
    let run = prunr("example", &["check", "--json"]);
    assert_eq!(run.code, 1);
    let expected = r#"{
  "findings": [
    { "kind": "unused-file", "file": "src/legacy-report.js" },
    { "kind": "unused-export", "file": "src/invoices.js", "symbol": "cancelInvoice" },
    { "kind": "unused-export", "file": "src/money.js", "symbol": "Money.fromCents" },
    { "kind": "unused-export", "file": "src/money.js", "symbol": "Money.invoiceFor" },
    { "kind": "unused-dependency", "package": "left-pad" },
    { "kind": "missing-dependency", "file": "src/index.js", "package": "dotenv" },
    { "kind": "circular-import", "cycle": ["src/invoices.js", "src/money.js", "src/invoices.js"] },
    { "kind": "unresolved-require", "file": "src/index.js", "specifier": "require(process.env.PLUGIN)" }
  ]
}"#;
    let actual: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let expected: serde_json::Value = serde_json::from_str(expected).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn json_output_of_a_clean_project_is_an_empty_list() {
    let run = prunr("clean", &["check", "--json"]);
    assert_eq!(run.code, 0);
    let actual: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(actual, serde_json::json!({ "findings": [] }));
}

#[test]
fn a_missing_config_is_an_error() {
    let run = check("missing-config");
    assert_eq!(run.code, 2);
    assert_eq!(run.stdout, "");
    assert!(run.stderr.starts_with("error: "), "{}", run.stderr);
    assert!(
        run.stderr.contains("prunr.json not found"),
        "{}",
        run.stderr
    );
}

#[test]
fn a_file_that_does_not_parse_and_is_reached_is_a_warning() {
    let run = check("syntax-error");
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(
        run.stdout.starts_with("unparsed-file         index.js: "),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout
            .ends_with("(warning)\n\nerrors: 0, warnings: 1\n"),
        "{}",
        run.stdout
    );
}

#[test]
fn jsx_in_js_files_top_level_return_and_unreached_broken_files_do_not_stop_the_check() {
    let run = check("unparsable");
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "unused-file           fixtures/broken.js\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn an_unknown_command_is_a_usage_error() {
    for args in [
        &[][..],
        &["nope"],
        &["check", "--nope"],
        &["check", "--json", "--github"],
        &["check", "--since"],
        &["fix", "--nope"],
        &["check", "--include"],
        &["fix", "--exclude"],
        &["--version"],
    ] {
        let run = prunr("clean", args);
        assert_eq!(run.code, 2, "{args:?}");
        assert_eq!(
            run.stderr,
            "usage: sugomi dead [check] [--json | --github | --sarif | --codeclimate | --markdown | --summary] [--production | --strict] [--since <ref>] [--workspace <dir>] [--include <kinds>] [--exclude <kinds>] [--watch] | sugomi dead fix [--dry-run] [--format] [--test-only] [--include <kinds>] [--exclude <kinds>] | sugomi dead why <file | file:export | package> | sugomi dead baseline | sugomi dead init | sugomi dead lsp | sugomi dead schema\n",
            "{args:?}"
        );
    }
}

#[test]
fn an_entry_that_is_not_a_source_file_is_an_error() {
    let run = check("entry-not-source");
    assert_eq!(run.code, 2);
    assert_eq!(
        run.stderr,
        "error: entry matches no source file: data.json\n"
    );
}

#[test]
fn what_only_tests_use_is_dead_in_production() {
    let run = check("test-only");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           lib/legacy.js (only tests use it)\n\
         unused-export         lib/math.js: mul\n\
         unused-export         lib/math.js: sub (only tests use it)\n\
         misplaced-dependency  supertest: only tests use it, move it to devDependencies\n\
         \n\
         errors: 4, warnings: 0\n"
    );
}

#[test]
fn json_marks_what_only_tests_use() {
    let run = prunr("test-only", &["check", "--json"]);
    let actual: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let expected = serde_json::json!({ "findings": [
        { "kind": "unused-file", "file": "lib/legacy.js", "testOnly": true },
        { "kind": "unused-export", "file": "lib/math.js", "symbol": "mul" },
        { "kind": "unused-export", "file": "lib/math.js", "symbol": "sub", "testOnly": true },
        { "kind": "misplaced-dependency", "package": "supertest" },
    ]});
    assert_eq!(actual, expected);
}

#[test]
fn ignored_dependencies_are_left_out_of_the_dependency_checks() {
    let run = check("dependencies-ignore");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     left-pad\n\nerrors: 1, warnings: 0\n"
    );
}

fn run_in(dir: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_prunr"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    Run {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

#[test]
fn init_writes_a_config_that_check_can_run() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("package.json"), r#"{ "main": "index.js" }"#).unwrap();
    std::fs::write(dir.path().join("index.js"), "").unwrap();
    let run = run_in(dir.path(), &["init"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stdout, "created prunr.json\n");
    assert_eq!(run_in(dir.path(), &["check"]).stdout, "No findings.\n");
    let again = run_in(dir.path(), &["init"]);
    assert_eq!(again.code, 2);
    assert_eq!(again.stderr, "error: prunr.json already exists\n");
}

#[test]
fn init_translates_a_knip_config_and_says_what_it_left_out() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("knip.json"),
        r#"{ "entry": ["index.js"], "ignore": ["gen/**"], "project": ["**"] }"#,
    )
    .unwrap();
    std::fs::write(dir.path().join("index.js"), "").unwrap();
    std::fs::create_dir(dir.path().join("gen")).unwrap();
    std::fs::write(dir.path().join("gen/stub.js"), "").unwrap();
    let run = run_in(dir.path(), &["init"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "created prunr.json from knip.json\n\
         not translated (no equivalent in prunr): project\n"
    );
    assert_eq!(run_in(dir.path(), &["check"]).stdout, "No findings.\n");
}

#[test]
fn schema_prints_the_published_schema() {
    let run = prunr("clean", &["schema"]);
    assert_eq!(run.code, 0);
    let published =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("schema.json")).unwrap();
    assert_eq!(run.stdout, published);
}

#[test]
fn a_cycle_is_the_same_entry_whichever_file_reaches_it_first() {
    let run = check("circular-from-b");
    assert_eq!(
        run.stdout,
        "circular-import       a.js -> b.js -> c.js -> a.js\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn the_baseline_hides_known_findings_and_flags_fixed_ones() {
    let run = check("baseline");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         math.js: mul\n\
         stale-baseline        unused-export math.js: div (fixed: run `sugomi dead baseline`)\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn json_lists_stale_baseline_entries_apart() {
    let run = prunr("baseline", &["check", "--json"]);
    let actual: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let expected = serde_json::json!({
        "findings": [{ "kind": "unused-export", "file": "math.js", "symbol": "mul" }],
        "stale": [{ "kind": "unused-export", "file": "math.js", "symbol": "div" }],
    });
    assert_eq!(actual, expected);
}

/// A copy of a fixture, for commands that write to it.
fn copy(fixture: &str) -> tempfile::TempDir {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let dir = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), dir.path().join(entry.file_name())).unwrap();
    }
    dir
}

#[test]
fn baseline_records_the_current_findings() {
    let dir = copy("baseline");
    let run = run_in(dir.path(), &["baseline"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stdout, "wrote .prunr-baseline.json: 2 findings\n");
    let first = std::fs::read(dir.path().join(".prunr-baseline.json")).unwrap();
    assert_eq!(run_in(dir.path(), &["check"]).stdout, "No findings.\n");

    run_in(dir.path(), &["baseline"]);
    assert_eq!(
        std::fs::read(dir.path().join(".prunr-baseline.json")).unwrap(),
        first
    );

    let math = std::fs::read_to_string(dir.path().join("math.js")).unwrap();
    std::fs::write(dir.path().join("math.js"), format!("// moved\n\n{math}")).unwrap();
    let moved = run_in(dir.path(), &["check"]);
    assert_eq!(
        moved.code, 0,
        "moving code does not invalidate the baseline"
    );
}

#[test]
fn baseline_records_only_what_the_rules_and_ignore_report() {
    let dir = copy_tree("rules-and-ignore");
    let config = dir.path().join("prunr.json");
    let text = std::fs::read_to_string(&config).unwrap();
    let text = text.replacen('{', "{\n  \"baseline\": \".prunr-baseline.json\",", 1);
    std::fs::write(&config, text).unwrap();
    let run = run_in(dir.path(), &["baseline"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stdout, "wrote .prunr-baseline.json: 2 findings\n");
    let baseline = std::fs::read_to_string(dir.path().join(".prunr-baseline.json")).unwrap();
    assert!(baseline.contains("unused-export"), "{baseline}");
    assert!(
        baseline.contains("unresolved-require"),
        "an error under the rules: {baseline}"
    );
    assert!(
        !baseline.contains("circular-import"),
        "a warning under the rules"
    );
    assert!(!baseline.contains("left-pad"), "off in the rules");
    assert!(!baseline.contains("stub"), "ignored");
}

#[test]
fn baseline_needs_a_baseline_file_in_the_config() {
    let run = prunr("clean", &["baseline"]);
    assert_eq!(run.code, 2);
    assert_eq!(
        run.stderr,
        "error: set baseline in prunr.json to use sugomi dead baseline\n"
    );
}

#[test]
fn an_invalid_baseline_is_an_error() {
    let dir = copy("baseline");
    std::fs::write(dir.path().join(".prunr-baseline.json"), "{ nope").unwrap();
    let run = run_in(dir.path(), &["check"]);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr
            .starts_with("error: invalid baseline .prunr-baseline.json: "),
        "{}",
        run.stderr
    );
}

#[test]
fn unused_locals_are_left_to_biome() {
    let run = check("unused-locals");
    assert_eq!(run.code, 0);
    assert_eq!(run.stdout, "No findings.\n");
}

#[test]
fn a_require_whose_binding_is_never_used_is_an_unused_import() {
    let run = check("unused-import");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         math.js: sub\n\
         unused-import         index.js: fs from node:fs\n\
         unused-import         index.js: lodash from lodash\n\
         unused-import         index.js: sub from ./math\n\
         \n\
         errors: 4, warnings: 0\n"
    );
}

#[test]
fn a_require_with_a_pattern_uses_every_file_it_can_reach() {
    let run = check("dynamic-require-pattern");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           handlers/deep/too-deep.js\n\
         unused-file           jobs/helper.js\n\
         unresolved-require    index.js: require(`${name}/plugin`) (warning)\n\
         unresolved-require    index.js: require(`./missing/${name}`) (warning)\n\
         \n\
         errors: 2, warnings: 2\n"
    );
}

#[test]
fn a_package_the_scripts_run_is_used() {
    let run = check("script-dependencies");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     left-pad\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn esm_and_commonjs_share_one_graph() {
    let run = check("esm");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/unused.js\n\
         unused-export         src/greet.js: whisper\n\
         unused-export         src/legacy-named.cjs: other\n\
         unused-export         src/legacy.cjs: stop\n\
         unused-export         src/math.mjs: sub\n\
         unused-export         src/math.mjs: unusedBinding\n\
         unused-import         src/index.js: unusedBinding from ./math.mjs\n\
         \n\
         errors: 7, warnings: 0\n"
    );
}

#[test]
fn a_typescript_project_is_read_like_the_compiler_resolves_it() {
    let run = check("typescript");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         src/format.ts: unusedFormat\n\
         unused-export         src/math.ts: sub\n\
         unused-export         src/ui/button.tsx: IconButton\n\
         unused-export         src/ui/card.tsx: Card\n\
         unused-type           src/types.ts: Unused\n\
         unused-dependency     @types/express\n\
         \n\
         errors: 6, warnings: 0\n"
    );
}

#[test]
fn a_reexport_forwards_uses_to_where_the_export_is_defined() {
    let run = check("reexports");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         src/greek.js: beta\n\
         unused-export         src/internal.js: other\n\
         unused-export         src/tools/hammer.js: nail\n\
         unused-export         src/tools/index.js: local\n\
         unused-export         src/tools/legacy.cjs: stop\n\
         unused-export         src/tools/saw.js: saw\n\
         \n\
         errors: 6, warnings: 0\n"
    );
}

#[test]
fn a_types_package_is_used_with_the_package_it_types() {
    let run = check("types-packages");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     @types/unused-lib\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn jest_finds_its_tests_and_what_its_config_loads() {
    let run = check("jest");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         src/math.js: sub (only tests use it)\n\
         misplaced-dependency  jest-junit: only tests use it, move it to devDependencies\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn vitest_finds_its_tests_and_what_its_config_loads() {
    let run = check("vitest");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/legacy.spec.ts\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn a_comment_ignores_an_export_or_a_file_and_must_ignore_something() {
    let run = check("ignore-comments");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-export         src/legacy.cjs: gone\n\
         unused-export         src/lib.js: dead\n\
         unused-ignore         src/index.js:8: ignores nothing\n\
         unused-ignore         src/lib.js:12: ignores nothing\n\
         unused-ignore         src/lib.js:17: ignores nothing\n\
         unused-ignore         src/used-file.js:1: ignores nothing\n\
         \n\
         errors: 6, warnings: 0\n"
    );
}

#[test]
fn github_output_annotates_each_finding_where_it_is() {
    let run = prunr("example", &["check", "--github"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "::error file=src/legacy-report.js,title=unused-file::src/legacy-report.js\n\
         ::error file=src/invoices.js,line=11,title=unused-export::src/invoices.js: cancelInvoice\n\
         ::error file=src/money.js,line=10,title=unused-export::src/money.js: Money.fromCents\n\
         ::error file=src/money.js,line=13,title=unused-export::src/money.js: Money.invoiceFor\n\
         ::error file=package.json,line=4,title=unused-dependency::left-pad\n\
         ::error file=src/index.js,line=2,title=missing-dependency::src/index.js: dotenv\n\
         ::error file=src/invoices.js,line=1,title=circular-import::src/invoices.js -> src/money.js -> src/invoices.js\n\
         ::warning file=src/index.js,line=9,title=unresolved-require::src/index.js: require(process.env.PLUGIN)\n\
         \n\
         errors: 7, warnings: 1\n"
    );
}

#[test]
fn github_output_annotates_stale_baseline_entries_and_the_rest_of_the_findings() {
    let run = prunr("baseline", &["check", "--github"]);
    assert_eq!(
        run.stdout,
        "::error file=math.js,line=3,title=unused-export::math.js: mul\n\
         ::error title=stale-baseline::unused-export math.js: div (fixed: run `sugomi dead baseline`)\n\
         \n\
         errors: 2, warnings: 0\n"
    );
    let run = prunr("clean", &["check", "--github"]);
    assert_eq!(run.stdout, "No findings.\n");
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "user.name=prunr",
            "-c",
            "user.email=prunr@example.com",
        ])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(status.status.success(), "{status:?}");
}

/// A git repository with the `clean` fixture in `app/`, committed.
fn repository() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    let app = repo.path().join("app");
    std::fs::create_dir(&app).unwrap();
    let clean = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clean");
    for entry in std::fs::read_dir(&clean).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), app.join(entry.file_name())).unwrap();
    }
    std::fs::write(repo.path().join(".gitignore"), "node_modules/\n").unwrap();
    let modules = app.join("node_modules/lodash");
    std::fs::create_dir_all(&modules).unwrap();
    std::fs::write(modules.join("package.json"), r#"{ "name": "lodash" }"#).unwrap();
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "clean"]);
    repo
}

#[test]
fn since_reports_only_what_is_new_since_a_commit() {
    let repo = repository();
    let app = repo.path().join("app");
    std::fs::write(app.join("legacy.js"), "exports.old = 1;\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(
        repo.path(),
        &["commit", "-qm", "a dead file, already there"],
    );
    let run = run_in(&app, &["check", "--since", "HEAD"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stdout, "No findings.\n");
    std::fs::write(app.join("other.js"), "exports.fresh = 1;\n").unwrap();
    let run = run_in(&app, &["check", "--since", "HEAD", "--json"]);
    assert_eq!(run.code, 1);
    let actual: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(
        actual,
        serde_json::json!({ "findings": [{ "kind": "unused-file", "file": "other.js" }] })
    );
    assert_eq!(
        run_in(&app, &["check"]).code,
        1,
        "without --since, both are reported"
    );
}

#[test]
fn since_finds_an_export_a_change_elsewhere_left_unused() {
    let repo = repository();
    let app = repo.path().join("app");
    let index = std::fs::read_to_string(app.join("index.js")).unwrap();
    assert!(index.contains("require("), "{index}");
    let before = run_in(&app, &["check", "--since", "HEAD"]);
    assert_eq!(before.stdout, "No findings.\n");
    std::fs::write(app.join("index.js"), "").unwrap();
    let run = run_in(&app, &["check", "--since", "HEAD"]);
    assert_eq!(run.code, 1);
    assert!(run.stdout.starts_with("unused-file"), "{}", run.stdout);
}

#[test]
fn since_needs_a_commit_git_knows() {
    let repo = repository();
    let run = run_in(&repo.path().join("app"), &["check", "--since", "nope"]);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.starts_with("error: cannot check out nope: "),
        "{}",
        run.stderr
    );
    let outside = copy("clean");
    let run = run_in(outside.path(), &["check", "--since", "HEAD"]);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr
            .starts_with("error: --since needs a git repository: "),
        "{}",
        run.stderr
    );
}

#[test]
fn since_a_commit_without_the_project_reports_everything() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::write(repo.path().join("README.md"), "empty\n").unwrap();
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "before the project"]);
    let app = repo.path().join("app");
    let example = copy("destructuring");
    std::fs::create_dir(&app).unwrap();
    for entry in std::fs::read_dir(example.path()).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_file() {
            std::fs::copy(entry.path(), app.join(entry.file_name())).unwrap();
        }
    }
    let run = run_in(&app, &["check", "--since", "HEAD"]);
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, run_in(&app, &["check"]).stdout);
}

#[test]
fn since_without_git_is_an_error() {
    let dir = copy("clean");
    let output = Command::new(env!("CARGO_BIN_EXE_prunr"))
        .args(["check", "--since", "HEAD"])
        .current_dir(dir.path())
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.starts_with("error: --since needs a git repository: "),
        "{stderr}"
    );
}

#[test]
fn github_output_annotates_an_ignore_comment_at_its_line() {
    let run = prunr("ignore-comments", &["check", "--github"]);
    assert!(
        run.stdout.contains(
            "::error file=src/lib.js,line=12,title=unused-ignore::src/lib.js:12: ignores nothing\n"
        ),
        "{}",
        run.stdout
    );
}

#[test]
fn baseline_without_a_config_is_an_error() {
    let run = prunr("missing-config", &["baseline"]);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("prunr.json not found"),
        "{}",
        run.stderr
    );
}

/// A copy of a fixture with its subdirectories.
fn copy_tree(fixture: &str) -> tempfile::TempDir {
    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(fixture),
        dir.path(),
    );
    dir
}

fn read(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap()
}

#[test]
fn fix_removes_what_check_reports_until_nothing_more_can_go() {
    let dir = copy_tree("fix");
    let run = run_in(dir.path(), &["fix"]);
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "fixed unused-file           src/dead.js\n\
         fixed unused-file           src/only-dead.js\n\
         fixed unused-export         src/greet.mjs: local\n\
         fixed unused-export         src/greet.mjs: unusedConst\n\
         fixed unused-export         src/legacy.js: default\n\
         fixed unused-export         src/math.js: sub\n\
         fixed unused-import         src/greet.mjs: writeFile from node:fs/promises\n\
         fixed unused-import         src/index.js: fs from fs\n\
         fixed unused-import         src/index.js: legacy from ./legacy\n\
         fixed unused-import         src/index.js: unusedHelper from ./math\n\
         fixed unused-ignore         src/greet.mjs:9: ignores nothing\n\
         fixed unused-dependency     left-pad\n\
         fixed misplaced-dependency  supertest: only tests use it, move it to devDependencies\n\
         fixed unused-file           src/legacy.js\n\
         \n\
         unused-export         src/math.js: mul (only tests use it)\n\
         \n\
         errors: 1, warnings: 0\n"
    );
    let root = dir.path();
    assert!(!root.join("src/dead.js").exists());
    assert!(!root.join("src/only-dead.js").exists());
    assert!(
        !root.join("src/legacy.js").exists(),
        "the second round removes it"
    );
    assert_eq!(
        read(root, "src/index.js"),
        "const { add } = require(\"./math\");\n\
         const _ = require(\"lodash\");\n\
         const { greet, stillUsed } = require(\"./greet.mjs\");\n\
         \n\
         console.log(add(1, 2), _.chunk, greet(), stillUsed);\n"
    );
    assert_eq!(
        read(root, "src/math.js"),
        "exports.add = (a, b) => a + b;\nexports.mul = (a, b) => a * b;\n"
    );
    assert_eq!(
        read(root, "src/greet.mjs"),
        "import { readFile } from \"node:fs/promises\";\n\
         \n\
         export function greet() {\n  return readFile;\n}\n\
         \n\
         export const stillUsed = 2;\n"
    );
    assert_eq!(
        read(root, "package.json"),
        "{\n  \"name\": \"fix\",\n  \"private\": true,\n  \"dependencies\": {\n    \"lodash\": \"^4.17.0\"\n  },\n  \"devDependencies\": {\n    \"jest\": \"^29.0.0\",\n    \"supertest\": \"^7.0.0\"\n  },\n  \"scripts\": { \"test\": \"jest\" }\n}\n"
    );
    let again = run_in(root, &["fix"]);
    assert_eq!(
        again.stdout,
        "unused-export         src/math.js: mul (only tests use it)\n\nerrors: 1, warnings: 0\n",
        "a second run has nothing left to fix"
    );
}

#[test]
fn fix_test_only_removes_what_only_tests_use_and_lists_the_imports_it_breaks() {
    let dir = copy_tree("fix-test-only");
    let root = dir.path();
    let tests = [
        read(root, "test/math.test.js"),
        read(root, "test/shutdown.test.js"),
    ];
    let plain = run_in(root, &["fix"]);
    assert_eq!(plain.code, 1);
    assert!(
        root.join("src/shutdown.js").exists(),
        "only with --test-only"
    );
    assert_eq!(
        plain.stdout,
        "unused-file           src/shutdown.js (only tests use it)\n\
         unused-export         src/math.js: mul (only tests use it)\n\
         \nerrors: 2, warnings: 0\n"
    );
    let dry = run_in(root, &["fix", "--test-only", "--dry-run"]);
    assert!(
        dry.stdout.ends_with(
            "\ntests to review, the imports they would lose:\n\
             \x20 test/math.test.js:1: mul from src/math.js\n\
             \x20 test/shutdown.test.js:2: src/shutdown.js\n"
        ),
        "{}",
        dry.stdout
    );
    assert!(root.join("src/shutdown.js").exists());
    let run = run_in(root, &["fix", "--test-only"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "fixed unused-file           src/shutdown.js (only tests use it)\n\
         fixed unused-export         src/math.js: mul (only tests use it)\n\
         \ntests to review, the imports they lost:\n\
         \x20 test/math.test.js:1: mul from src/math.js\n\
         \x20 test/shutdown.test.js:2: src/shutdown.js\n\
         \nunresolved-require    test/shutdown.test.js: ../src/shutdown (warning)\n\
         \nerrors: 0, warnings: 1\n"
    );
    assert!(!root.join("src/shutdown.js").exists());
    assert_eq!(
        read(root, "src/math.js"),
        "exports.add = (a, b) => a + b;\n"
    );
    assert_eq!(
        [
            read(root, "test/math.test.js"),
            read(root, "test/shutdown.test.js"),
        ],
        tests,
        "tests are never edited"
    );
}

#[test]
fn fix_dry_run_says_what_it_would_do_and_changes_nothing() {
    let dir = copy_tree("fix");
    let before = read(dir.path(), "src/index.js");
    let run = run_in(dir.path(), &["fix", "--dry-run"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(
        run.stdout
            .starts_with("would fix unused-file           src/dead.js\n"),
        "{}",
        run.stdout
    );
    assert!(
        !run.stdout.contains("unused-file           src/legacy.js"),
        "the dry run stops at the first round: {}",
        run.stdout
    );
    assert_eq!(read(dir.path(), "src/index.js"), before);
    assert!(dir.path().join("src/dead.js").exists());
}

#[test]
fn fix_fixes_only_the_kinds_picked_and_leaves_ignored_files_and_rules_off_alone() {
    let dir = copy_tree("fix");
    let run = run_in(
        dir.path(),
        &["fix", "--include", "unused-dependency,misplaced-dependency"],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "fixed unused-dependency     left-pad\n\
         fixed misplaced-dependency  supertest: only tests use it, move it to devDependencies\n\
         \nNo findings.\n"
    );
    assert!(dir.path().join("src/dead.js").exists());
    std::fs::write(
        dir.path().join("prunr.json"),
        r#"{ "entries": { "production": ["src/index.js"], "test": ["test/**"] },
             "ignore": ["src/dead.js"], "rules": { "unused-import": "off" } }"#,
    )
    .unwrap();
    let before = read(dir.path(), "src/index.js");
    let run = run_in(
        dir.path(),
        &["fix", "--exclude", "unused-export,unused-ignore"],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "fixed unused-file           src/only-dead.js\n\nNo findings.\n"
    );
    assert!(dir.path().join("src/dead.js").exists());
    assert_eq!(read(dir.path(), "src/index.js"), before);
    let run = run_in(dir.path(), &["fix", "--include", "nope"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.stderr, "error: unknown kind of finding `nope`\n");
}

/// Installs a fake package in `dir` whose `bin` is a Node.js script with `source`.
fn fake_package(dir: &Path, package: &str, bin: &str, source: &str) {
    let folder = dir.join("node_modules").join(package);
    std::fs::create_dir_all(folder.join(bin).parent().unwrap()).unwrap();
    std::fs::write(folder.join(bin), source).unwrap();
    let manifest = match package {
        "prettier" => format!(r#"{{ "bin": {{ "prettier": "{bin}" }} }}"#),
        _ => format!(r#"{{ "bin": "{bin}" }}"#),
    };
    std::fs::write(folder.join("package.json"), manifest).unwrap();
}

#[test]
fn fix_format_runs_the_installed_formatter_on_the_files_it_changed() {
    let dir = copy_tree("fix");
    let run = run_in(dir.path(), &["fix", "--format"]);
    assert_eq!(run.code, 2);
    assert_eq!(
        run.stderr,
        "error: --format needs Biome or Prettier installed in node_modules\n"
    );
    assert!(dir.path().join("src/dead.js").exists());
    let log =
        "require('fs').appendFileSync('formatted.log', process.argv.slice(2).join(' ') + '\\n');";
    fake_package(dir.path(), "prettier", "bin/prettier.cjs", log);
    let run = run_in(dir.path(), &["fix", "--format"]);
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        read(dir.path(), "formatted.log"),
        "--write package.json src/greet.mjs src/index.js src/math.js\n"
    );

    let dir = copy_tree("fix");
    fake_package(dir.path(), "prettier", "bin/prettier.cjs", log);
    fake_package(dir.path(), "@biomejs/biome", "bin/biome", log);
    run_in(
        dir.path(),
        &["fix", "--format", "--include", "unused-dependency"],
    );
    assert_eq!(
        read(dir.path(), "formatted.log"),
        "format --write package.json\n"
    );

    let dir = copy_tree("fix");
    fake_package(dir.path(), "prettier", "bin/prettier.cjs", log);
    let output = Command::new(env!("CARGO_BIN_EXE_prunr"))
        .args(["fix", "--format"])
        .current_dir(dir.path())
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("error: cannot run node: "), "{stderr}");

    let dir = copy_tree("fix");
    let fail = "process.stderr.write('cannot format'); process.exit(3);";
    fake_package(dir.path(), "@biomejs/biome", "bin/biome", fail);
    let run = run_in(dir.path(), &["fix", "--format"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.stderr, "error: @biomejs/biome failed: cannot format\n");
}

#[test]
fn fix_leaves_baseline_findings_alone() {
    let dir = copy("baseline");
    let math = read(dir.path(), "math.js");
    let run = run_in(dir.path(), &["fix"]);
    assert!(
        run.stdout
            .starts_with("fixed unused-export         math.js: mul\n"),
        "{}",
        run.stdout
    );
    assert!(read(dir.path(), "math.js").contains("exports.sub"));
    assert_ne!(read(dir.path(), "math.js"), math);
}

#[test]
fn fix_leaves_what_it_cannot_remove_safely() {
    let dir = copy_tree("fix-partial");
    let run = run_in(dir.path(), &["fix"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "fixed unused-export         lib.js: b\n\
         fixed unused-export         lib.js: c\n\
         fixed unused-export         lib.js: onlyUnused\n\
         fixed unused-import         index.js: b from ./lib.js\n\
         fixed unused-import         index.js: c from ./lib.js\n\
         fixed unused-import         index.js: onlyUnused from ./lib.js\n\
         \n\
         unused-export         anon.js: default\n\
         unused-export         lib.js: shared\n\
         unused-import         cjs.cjs: z from ./other.js\n\
         \n\
         errors: 3, warnings: 0\n",
        "an export keyword shared with a used name, a default with side effects and a require \
         in a declaration of several names stay"
    );
    assert_eq!(
        read(dir.path(), "index.js"),
        "import def, { a } from \"./lib.js\";\n\
         import whole from \"./lib.js\";\n\
         import * as ns from \"./other.js\";\n\
         import \"./anon.js\";\n\
         import \"./cjs.cjs\";\n\
         \n\
         console.log(def, a, whole, ns.x);\n"
    );
    assert_eq!(
        read(dir.path(), "lib.js"),
        "export const a = 1, shared = 2;\nexport default 42;\n"
    );
}

#[test]
fn fix_without_a_config_is_an_error() {
    let run = prunr("missing-config", &["fix"]);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("prunr.json not found"),
        "{}",
        run.stderr
    );
}

#[cfg(unix)]
#[test]
fn fix_says_which_file_it_could_not_change() {
    use std::os::unix::fs::PermissionsExt;
    let dir = copy_tree("require-static");
    let lib = dir.path().join("lib");
    std::fs::set_permissions(&lib, std::fs::Permissions::from_mode(0o555)).unwrap();
    let run = run_in(dir.path(), &["fix"]);
    std::fs::set_permissions(&lib, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.starts_with("error: ") && run.stderr.contains("lib/unused.js: "),
        "{}",
        run.stderr
    );
}

#[test]
fn a_jsdoc_import_type_uses_its_module() {
    let run = check("jsdoc-imports");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           lib/not-jsdoc.js\n\
         unused-export         lib/types.js: Draft\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn fix_deletes_the_declaration_an_export_leaves_unused() {
    let dir = copy_tree("fix-declarations");
    let run = run_in(dir.path(), &["fix"]);
    assert_eq!(run.code, 1, "{}{}", run.stdout, run.stderr);
    assert!(
        run.stdout
            .ends_with("\nunused-export         esm.js: notUsed\n\nerrors: 1, warnings: 0\n"),
        "an export keyword shared with a used name stays: {}",
        run.stdout
    );
    assert_eq!(
        read(dir.path(), "esm.js"),
        "/**\n * The header of the file stays.\n */\n\
         \n\
         export function used() {\n  return 1;\n}\n\
         \n\
         const sideEffect = Math.random();\n\
         \n\
         export const usedToo = 5, notUsed = 6;\n"
    );
    assert_eq!(
        read(dir.path(), "cjs.cjs"),
        "const kept = 1;\n\
         const also = kept;\n\
         \n\
         const computed = Date.now();\n\
         \n\
         module.exports = { kept, also };\n"
    );
}

#[test]
fn next_routes_are_entries_by_convention() {
    let run = check("nextjs");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           components/Dead.tsx\n\
         unused-export         components/Button.tsx: unusedVariant\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn nest_starts_at_its_main_and_tests_end_to_end() {
    let run = check("nestjs");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.service.ts\n\nerrors: 1, warnings: 0\n"
    );
}

const WORKSPACES_FINDINGS: &str = "unused-file           packages/lib/internal.js\n\
     unused-export         packages/shared/src/index.js: unused\n\
     unused-dependency     left-pad (packages/shared)\n\
     misplaced-dependency  supertest (packages/shared): only tests use it, move it to devDependencies\n\
     missing-dependency    packages/app/src/index.js: lodash\n\
     \n\
     errors: 5, warnings: 0\n";

#[test]
fn npm_workspaces_are_one_graph_with_dependencies_per_package() {
    let run = check("workspaces-npm");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, WORKSPACES_FINDINGS);
}

#[test]
fn workspace_shows_only_the_findings_of_one_package_on_the_whole_graph() {
    let run = prunr(
        "workspaces-npm",
        &["check", "--workspace", "packages/shared"],
    );
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "unused-export         packages/shared/src/index.js: unused\n\
         unused-dependency     left-pad (packages/shared)\n\
         misplaced-dependency  supertest (packages/shared): only tests use it, move it to devDependencies\n\
         \nerrors: 3, warnings: 0\n",
        "the export app uses stays alive"
    );
    let run = prunr(
        "workspaces-npm",
        &["check", "--workspace", "./packages/app/"],
    );
    assert_eq!(
        run.stdout,
        "missing-dependency    packages/app/src/index.js: lodash\n\nerrors: 1, warnings: 0\n"
    );
    let run = prunr("workspaces-npm", &["check", "--workspace", "."]);
    assert_eq!((run.code, run.stdout.as_str()), (0, "No findings.\n"));
    let run = prunr("baseline", &["check", "--workspace", "."]);
    assert!(
        run.stdout.contains("stale-baseline"),
        "the baseline of the package: {}",
        run.stdout
    );
    let run = prunr("workspaces-npm", &["check", "--workspace", "packages/nope"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.stderr, "error: unknown workspace `packages/nope`\n");
}

#[test]
fn summary_counts_the_findings_by_kind_and_by_package() {
    let run = prunr("workspaces-npm", &["check", "--summary"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "by kind:\n\
         \x20 unused-file           1\n\
         \x20 unused-export         1\n\
         \x20 unused-dependency     1\n\
         \x20 misplaced-dependency  1\n\
         \x20 missing-dependency    1\n\
         \nby package:\n\
         \x20 packages/app          1\n\
         \x20 packages/lib          1\n\
         \x20 packages/shared       3\n\
         \nerrors: 5, warnings: 0\n"
    );
    let run = prunr("rules-and-ignore", &["check", "--summary"]);
    assert_eq!(
        run.stdout,
        "by kind:\n\
         \x20 unused-export         1\n\
         \x20 circular-import       1\n\
         \x20 unresolved-require    1\n\
         \nby package:\n\
         \x20 .                     3\n\
         \nerrors: 2, warnings: 1\n"
    );
    let run = prunr("baseline", &["check", "--summary"]);
    assert_eq!(
        run.stdout,
        "by kind:\n\
         \x20 unused-export         1\n\
         \x20 stale-baseline        1\n\
         \nby package:\n\
         \x20 .                     2\n\
         \nerrors: 2, warnings: 0\n"
    );
    let run = prunr("pnpm-catalog", &["check", "--workspace", ".", "--summary"]);
    assert!(
        run.stdout.contains("  unused-catalog-entry  2\n"),
        "a catalog entry is in the root: {}",
        run.stdout
    );
    let dir = tempfile::tempdir().unwrap();
    let long = "packages/a-package-with-a-long-name";
    for (file, text) in [
        (
            "package.json",
            r#"{ "private": true, "workspaces": ["packages/*"] }"#,
        ),
        ("prunr.json", r#"{ "entries": { "production": [] } }"#),
        (
            "packages/a-package-with-a-long-name/package.json",
            r#"{ "private": true }"#,
        ),
        ("packages/a-package-with-a-long-name/dead.js", ""),
    ] {
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let run = run_in(dir.path(), &["check", "--summary"]);
    assert!(
        run.stdout.contains(&format!("\n  {long}  1\n")),
        "a long name keeps a gap before its count: {}",
        run.stdout
    );
    let run = prunr("clean", &["check", "--summary"]);
    assert_eq!((run.code, run.stdout.as_str()), (0, "No findings.\n"));
    let run = prunr("clean", &["check", "--summary", "--json"]);
    assert_eq!(run.code, 2, "--summary is an output format");
}

#[test]
fn a_root_dependency_only_packages_that_declare_it_themselves_use_is_unused() {
    let run = check("workspace-root-dependencies");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     eslint\n\
         unused-dependency     lodash\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn pnpm_workspaces_are_one_graph_with_dependencies_per_package() {
    let run = check("workspaces-pnpm");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, WORKSPACES_FINDINGS);
}

#[test]
fn json_names_the_package_of_a_dependency_finding() {
    let run = prunr("workspaces-npm", &["check", "--json"]);
    let actual: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert!(
        actual["findings"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!({
                "kind": "unused-dependency",
                "package": "left-pad",
                "workspace": "packages/shared"
            })),
        "{actual}"
    );
}

#[test]
fn github_annotates_a_dependency_of_a_package_in_its_package_json() {
    let run = prunr("workspaces-npm", &["check", "--github"]);
    assert!(
        run.stdout.contains(
            "::error file=packages/shared/package.json,line=7,title=unused-dependency::left-pad (packages/shared)\n"
        ),
        "{}",
        run.stdout
    );
}

#[test]
fn fix_edits_the_package_json_of_the_package() {
    let dir = copy_tree("workspaces-npm");
    let run = run_in(dir.path(), &["fix"]);
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stdout
            .contains("fixed unused-dependency     left-pad (packages/shared)\n"),
        "{}",
        run.stdout
    );
    let shared = read(dir.path(), "packages/shared/package.json");
    assert!(
        !shared.contains("left-pad") && shared.contains("lodash"),
        "{shared}"
    );
}

#[test]
fn an_invalid_package_json_of_a_package_is_an_error_that_names_it() {
    let dir = copy_tree("workspaces-npm");
    std::fs::write(dir.path().join("packages/lib/package.json"), "{ nope").unwrap();
    let run = run_in(dir.path(), &["check"]);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr
            .starts_with("error: invalid package.json: packages/lib/package.json: "),
        "{}",
        run.stderr
    );
}

#[test]
fn vite_starts_at_the_scripts_of_its_index_html() {
    let run = check("vite-react");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/components/Dead.tsx\n\
         unused-export         src/components/Button.tsx: unusedSize\n\
         unresolved-require    src/components/Button.tsx: /gone.svg (warning)\n\
         \n\
         errors: 2, warnings: 1\n"
    );
}

#[test]
fn the_files_scripts_run_are_entries() {
    let run = check("script-entries");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           input.js\n\
         unused-file           packages/tools/src/dead.ts\n\
         unused-file           src/dead.js\n\
         unused-file           src/never.js\n\
         unused-file           src/only-e2e.js (only tests use it)\n\
         \n\
         errors: 5, warnings: 0\n"
    );
}

#[test]
fn a_script_that_runs_the_build_starts_at_its_source() {
    let run = check("script-build");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/dead.ts\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn playwright_runs_its_test_dir_setup_reporters_and_web_servers() {
    let run = check("playwright");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/dead.js\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn drizzle_kit_loads_its_config_and_schema() {
    let run = check("drizzle");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/db/dead.ts\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn postcss_loads_the_plugins_its_config_names() {
    let run = check("postcss");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     unused-lib\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn vitest_reads_the_config_of_each_project() {
    let run = check("vitest-projects");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           apps/web/src/only-tests.js (only tests use it)\n\
         \n\
         errors: 1, warnings: 0\n"
    );
}

#[test]
fn a_package_another_used_package_needs_as_a_peer_is_used() {
    let run = check("peer-dependencies");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     orphan-peer\n\
         unused-dependency     unused-host\n\
         misplaced-dependency  test-helper-peer: only tests use it, move it to devDependencies\n\
         \n\
         errors: 3, warnings: 0\n"
    );
}

#[test]
fn the_stylesheets_a_file_imports_use_packages_too() {
    let run = check("css-imports");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     unused-lib\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn the_output_is_the_same_with_any_number_of_threads() {
    for fixture in ["example", "workspaces-pnpm", "script-entries", "vite-react"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(fixture);
        let one = Command::new(env!("CARGO_BIN_EXE_prunr"))
            .arg("check")
            .env("RAYON_NUM_THREADS", "1")
            .current_dir(dir)
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8(one.stdout).unwrap(),
            check(fixture).stdout,
            "{fixture}"
        );
    }
}

#[test]
fn a_package_any_package_json_above_the_file_declares_is_declared() {
    let run = check("nested-packages");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "missing-dependency    tests/smoke/cjs/a.test.js: chai\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn why_shows_the_chain_from_an_entry_to_a_file() {
    let run = prunr("example", &["why", "src/money.js"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "src/money.js is used in production:\n\
         \x20 src/index.js (entry)\n\
         \x20 -> src/money.js (src/index.js:4)\n"
    );
    let run = prunr("example", &["why", "src/legacy-report.js"]);
    assert_eq!(
        run.stdout,
        "src/legacy-report.js is not reached by any entry, and no file imports it.\n"
    );
}

#[test]
fn why_lists_the_files_that_use_an_export() {
    let run = prunr("example", &["why", "src/money.js:Money.format"]);
    assert_eq!(
        run.stdout,
        "src/money.js: Money.format is used by:\n\
         \x20 src/invoices.js:1 (production)\n"
    );
    let run = prunr("example", &["why", "src/invoices.js:cancelInvoice"]);
    assert_eq!(
        run.stdout,
        "src/invoices.js: cancelInvoice is used by no file.\n"
    );
}

#[test]
fn why_explains_exports_kept_by_an_entry_or_their_own_file_and_types_packages() {
    let dir = tempfile::tempdir().unwrap();
    for (path, content) in [
        (
            "package.json",
            r#"{ "devDependencies": { "@types/node": "22", "@types/chai": "4" } }"#,
        ),
        (
            "prunr.json",
            r#"{ "entries": { "production": ["index.js"] } }"#,
        ),
        ("index.js", "export const a = 1; export const b = 2; b;"),
    ] {
        std::fs::write(dir.path().join(path), content).unwrap();
    }
    let run = run_in(dir.path(), &["why", "index.js:b"]);
    assert_eq!(
        run.stdout,
        "index.js: b is used by:\n\
         \x20 an entry: its exports are its interface\n\
         \x20 its own file\n"
    );
    let run = run_in(dir.path(), &["why", "@types/chai"]);
    assert_eq!(
        run.stdout,
        "@types/chai is used by:\n\
         \x20 the types of chai, kept while chai is used\n"
    );
    let run = run_in(dir.path(), &["why", "@types/node"]);
    assert!(
        run.stdout.contains("the types of Node.js"),
        "{}",
        run.stdout
    );
}

#[test]
fn why_lists_what_uses_a_package() {
    let run = prunr("example", &["why", "express"]);
    assert_eq!(
        run.stdout,
        "express is used by:\n\
         \x20 src/index.js:1 (production)\n"
    );
    let run = prunr("example", &["why", "left-pad"]);
    assert_eq!(run.stdout, "left-pad is used by no file, script or tool.\n");
    let empty = tempfile::tempdir().unwrap();
    let run = run_in(empty.path(), &["why", "x"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("prunr.json"), "{}", run.stderr);
    let run = prunr("example", &["why", "nope"]);
    assert_eq!(run.code, 2);
    assert_eq!(
        run.stderr,
        "error: nope is not a file of the project nor a package it declares or imports\n"
    );
}

#[test]
fn why_explains_test_files_dead_importers_and_what_needs_a_package() {
    let dir = tempfile::tempdir().unwrap();
    for (path, content) in [
        (
            "package.json",
            r#"{
                "workspaces": ["web"],
                "scripts": { "lint": "eslint ." },
                "devDependencies": { "eslint": "9", "jest": "29", "ts-jest": "29" },
                "jest": { "preset": "ts-jest" }
            }"#,
        ),
        (
            "prunr.json",
            r#"{ "entries": { "production": ["index.js"], "test": ["a.test.js"] } }"#,
        ),
        (
            "web/package.json",
            r#"{ "dependencies": { "next": "15", "react": "19" } }"#,
        ),
        (
            "node_modules/next/package.json",
            r#"{ "peerDependencies": { "react": "19" } }"#,
        ),
        ("web/index.js", "require('react');"),
        ("index.js", "require('undeclared');"),
        ("a.test.js", "require('./helper').x();"),
        ("helper.js", "exports.x = () => {};"),
        ("dead.js", "require('./orphan');"),
        ("orphan.js", ""),
    ] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    let why = |target: &str| run_in(dir.path(), &["why", target]).stdout;
    assert_eq!(
        why("helper.js"),
        "helper.js is used only by tests:\n  a.test.js (test entry)\n  -> helper.js (a.test.js:1)\n"
    );
    assert_eq!(
        why("helper.js:x"),
        "helper.js: x is used by:\n  a.test.js:1 (test)\n"
    );
    assert_eq!(
        why("orphan.js"),
        "orphan.js is not reached by any entry. Imported by:\n  dead.js:1 (unreached)\n"
    );
    assert_eq!(
        why("eslint"),
        "eslint is used by:\n  a script of package.json\n"
    );
    assert_eq!(
        why("ts-jest"),
        "ts-jest is used by:\n  a tool configured in the project (test)\n"
    );
    assert_eq!(
        why("react"),
        "react is used by:\n  web/index.js:1 (production)\n  a framework of web (production)\n  a peer dependency of next\n"
    );
    assert_eq!(
        why("undeclared"),
        "undeclared is used by:\n  index.js:1 (production)\n"
    );
}

#[test]
fn sarif_reports_each_finding_as_a_result_of_its_rule() {
    let run = prunr("example", &["check", "--sarif"]);
    assert_eq!(run.code, 1);
    let sarif: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(sarif["version"], "2.1.0");
    let run0 = &sarif["runs"][0];
    assert_eq!(run0["tool"]["driver"]["name"], "prunr");
    let rules: Vec<&str> = run0["tool"]["driver"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["id"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"unused-export") && rules.contains(&"unresolved-require"));
    let results = run0["results"].as_array().unwrap();
    assert_eq!(results.len(), 8);
    let export = results
        .iter()
        .find(|result| result["ruleId"] == "unused-export")
        .unwrap();
    assert_eq!(export["level"], "error");
    assert_eq!(export["message"]["text"], "src/invoices.js: cancelInvoice");
    let location = &export["locations"][0]["physicalLocation"];
    assert_eq!(location["artifactLocation"]["uri"], "src/invoices.js");
    assert_eq!(location["region"]["startLine"], 11);
    let warning = results
        .iter()
        .find(|result| result["ruleId"] == "unresolved-require")
        .unwrap();
    assert_eq!(warning["level"], "warning");
}

#[test]
fn codeclimate_reports_gitlab_code_quality_issues() {
    let run = prunr("example", &["check", "--codeclimate"]);
    assert_eq!(run.code, 1);
    let issues: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let issues = issues.as_array().unwrap();
    assert_eq!(issues.len(), 8);
    let dependency = issues
        .iter()
        .find(|issue| issue["check_name"] == "unused-dependency")
        .unwrap();
    assert_eq!(dependency["description"], "left-pad");
    assert_eq!(dependency["severity"], "major");
    assert_eq!(dependency["location"]["path"], "package.json");
    assert_eq!(dependency["location"]["lines"]["begin"], 4);
    let fingerprints: std::collections::BTreeSet<&str> = issues
        .iter()
        .map(|issue| issue["fingerprint"].as_str().unwrap())
        .collect();
    assert_eq!(fingerprints.len(), 8, "fingerprints are unique");
    let warning = issues
        .iter()
        .find(|issue| issue["check_name"] == "unresolved-require")
        .unwrap();
    assert_eq!(warning["severity"], "minor");
}

#[test]
fn markdown_reports_a_table_for_a_pull_request_comment() {
    let run = prunr("example", &["check", "--markdown"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "### prunr: 7 errors, 1 warning\n\
         \n\
         | Finding | Where | What |\n\
         |---|---|---|\n\
         | `unused-file` | `src/legacy-report.js` | src/legacy-report.js |\n\
         | `unused-export` | `src/invoices.js:11` | src/invoices.js: cancelInvoice |\n\
         | `unused-export` | `src/money.js:10` | src/money.js: Money.fromCents |\n\
         | `unused-export` | `src/money.js:13` | src/money.js: Money.invoiceFor |\n\
         | `unused-dependency` | `package.json:4` | left-pad |\n\
         | `missing-dependency` | `src/index.js:2` | src/index.js: dotenv |\n\
         | `circular-import` | `src/invoices.js:1` | src/invoices.js -> src/money.js -> src/invoices.js |\n\
         | `unresolved-require` (warning) | `src/index.js:9` | src/index.js: require(process.env.PLUGIN) |\n"
    );
    let clean = prunr("clean", &["check", "--markdown"]);
    assert_eq!(clean.stdout, "### prunr: no findings\n");
}

#[test]
fn the_structured_reports_list_stale_baseline_entries_too() {
    let run = prunr("baseline", &["check", "--markdown"]);
    assert_eq!(
        run.stdout,
        "### prunr: 2 errors, 0 warnings\n\
         \n\
         | Finding | Where | What |\n\
         |---|---|---|\n\
         | `unused-export` | `math.js:3` | math.js: mul |\n\
         | `stale-baseline` | `prunr.json` | unused-export math.js: div (fixed: run `sugomi dead baseline`) |\n"
    );
    let sarif: serde_json::Value =
        serde_json::from_str(&prunr("baseline", &["check", "--sarif"]).stdout).unwrap();
    let stale = &sarif["runs"][0]["results"][1];
    assert_eq!(stale["ruleId"], "stale-baseline");
    assert!(stale["locations"][0]["physicalLocation"]["region"].is_null());
    let issues: serde_json::Value =
        serde_json::from_str(&prunr("baseline", &["check", "--codeclimate"]).stdout).unwrap();
    assert_eq!(issues[1]["location"]["lines"]["begin"], 1);
}

#[test]
fn strict_mode_holds_each_package_to_its_own_dependencies() {
    // Hoisting makes it all work in the repository, so without `--strict` there is nothing.
    assert_eq!(check("strict-mode").stdout, "No findings.\n");
    assert_eq!(
        prunr("strict-mode", &["check", "--production"]).stdout,
        "No findings.\n"
    );
    // Installed alone, a package has only its own `dependencies` and peers: not the root's, and
    // what it publishes not its `devDependencies` either (a peer also there is fine; its build
    // scripts run where they are installed). An import of types only is gone once compiled,
    // unless the declarations the package publishes have it. A required peer nothing uses is
    // unused.
    let run = prunr("strict-mode", &["check", "--strict"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     graphql (packages/lib)\n\
         unused-dependency     lodash\n\
         missing-dependency    packages/app/src/index.js: lodash\n\
         missing-dependency    packages/lib/src/index.ts: lodash\n\
         missing-dependency    packages/lib/src/index.ts: zod\n\
         missing-dependency    packages/lib/types.d.ts: csstype\n\
         \n\
         errors: 6, warnings: 0\n"
    );
}

#[test]
fn production_mode_reports_only_what_goes_to_production() {
    let run = check("production-mode");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/dead.js\n\
         unused-import         test/a.test.js: helper from ./helper\n\
         unused-dependency     left-pad\n\
         unused-dependency     lodash\n\
         missing-dependency    test/a.test.js: undeclared-test-lib\n\
         circular-import       test/cycle-a.js -> test/cycle-b.js -> test/cycle-a.js\n\
         \n\
         errors: 6, warnings: 0\n"
    );
    let run = prunr("production-mode", &["check", "--production"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/dead.js\n\
         unused-dependency     lodash\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn the_root_package_can_import_the_packages_of_the_repository_without_declaring_them() {
    let run = check("workspace-root-imports");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "missing-dependency    packages/app/src/index.js: @x/lib\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn mocha_runs_the_specs_its_config_and_scripts_name() {
    let run = check("mocha");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           lib/dead.js\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn node_test_tap_and_lab_run_their_default_test_files() {
    let run = check("node-test");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/only-tests.js (only tests use it)\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn declaration_files_non_packages_vendored_packages_and_test_fixtures_are_not_findings() {
    let run = check("test-data");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           client/src/index.ts (only tests use it)\n\
         unused-file           src/dead.js\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn jest_mocks_and_module_name_mapper_resolve_their_names() {
    let run = check("aliases/jest");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/lib/math.js (only tests use it)\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn vite_resolve_alias_resolves_its_names() {
    let run = check("aliases/vite");
    assert_eq!(run.code, 0, "{}", run.stdout);
    assert_eq!(
        run.stdout,
        "unresolved-require    src/main.js: @/generated/data.json (warning)\n\
         \nerrors: 0, warnings: 1\n",
        "a name an alias maps to nothing is reported as the code writes it"
    );
}

#[test]
fn the_tsconfig_uses_the_packages_it_extends_types_and_plugins_and_runs_type_tests() {
    let run = check("typescript-config");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     unused-dev\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn the_scripts_of_vue_svelte_astro_and_mdx_files_are_part_of_the_graph() {
    let run = check("single-file-components");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/Orphan.vue\nunused-export         src/util.ts: unused\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn the_packages_eslint_prettier_babel_and_commitlint_configs_name_are_used() {
    let run = check("tool-configs");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-dependency     unused-dev\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn a_package_compiles_only_the_files_its_own_plugins_compile() {
    let run = check("compilers-per-package");
    assert_eq!(run.code, 0, "{}", run.stdout);
    assert_eq!(run.stdout, "No findings.\n");
}

#[test]
fn sveltekit_routes_hooks_and_aliases_are_part_of_the_graph() {
    let run = check("sveltekit");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/lib/orphan.js\nunused-export         src/lib/format.js: unused\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn nuxt_pages_components_composables_and_aliases_are_part_of_the_graph() {
    let run = check("nuxt");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           orphan.ts\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn storybook_cypress_husky_lint_staged_tailwind_prisma_and_bundlers_are_read() {
    let run = check("more-tool-configs");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn biome_oxlint_stryker_c8_typedoc_release_tools_rspack_rsbuild_wrangler_and_lefthook_are_read() {
    let run = check("release-and-quality-tools");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn angular_workspace_entries_polyfills_builders_and_karma_are_read() {
    let run = check("angular");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn astro_content_collections_middleware_and_config_are_part_of_the_graph() {
    let run = check("astro");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/components/Orphan.astro\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn react_router_routes_root_and_generated_types_are_part_of_the_graph() {
    let run = check("react-router");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           app/orphan.ts\nunused-export         app/lib/greet.ts: unused\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn vitepress_pages_theme_and_page_scripts_are_part_of_the_graph() {
    let run = check("vitepress");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           docs/.vitepress/theme/components/Orphan.vue\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn knex_sequelize_and_typeorm_migrations_seeds_models_and_entities_are_entries() {
    let run = check("migrations-and-orms");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn pm2_apps_the_file_nodemon_runs_and_serverless_handlers_are_entries() {
    let run = check("process-managers");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn turbo_nx_lerna_graphql_codegen_and_release_it_configs_are_read() {
    let run = check("monorepo-tools");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn docusaurus_pages_theme_config_plugins_and_its_modules_are_part_of_the_graph() {
    let run = check("docusaurus");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/components/Orphan.js\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn electron_expo_and_sentry_entries_hooks_and_config_plugins_are_read() {
    let run = check("app-platforms");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/mobile/lib/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn gatsby_and_eleventy_api_files_pages_templates_data_and_plugins_are_entries() {
    let run = check("gatsby-and-eleventy");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/components/orphan.js\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn bundler_configs_entries_script_arguments_and_plugins_are_read() {
    let run = check("bundlers");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn css_and_svg_tool_configs_presets_plugins_and_the_uno_css_module_are_read() {
    let run = check("css-and-assets");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn release_scaffolding_and_i18n_tool_configs_are_used() {
    let run = check("release-and-scaffolding");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn code_generator_configs_their_plugins_and_generated_artifacts_are_read() {
    let run = check("code-generators");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn next_intl_next_mdx_tanstack_router_filesystem_routing_react_email_and_remotion_entries() {
    let run = check("react-frameworks");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/video/src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn react_native_metro_expo_router_electron_forge_and_electron_vite_entries_and_packages() {
    let run = check("mobile-and-desktop");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/evite/src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn fumadocs_rspress_and_the_astro_integrations_entries_and_packages() {
    let run = check("docs-sites");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/rspress/src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

/// The findings of a fixture whose only dead code is `src/orphan.ts` and `unused-dev`.
const ONLY_THE_ORPHANS: &str = "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n";

#[test]
fn cucumber_jasmine_nyc_evalite_and_rstest_tests_setup_files_and_packages_are_read() {
    let run = check("node-test-runners");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, ONLY_THE_ORPHANS);
}

#[test]
fn karma_playwright_ct_web_test_runner_webdriverio_maestro_and_msw_files_are_read() {
    let run = check("browser-test-runners");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, ONLY_THE_ORPHANS);
}

#[test]
fn lost_pixel_ladle_and_react_cosmos_configs_stories_and_fixtures_are_read() {
    let run = check("component-workshops");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, ONLY_THE_ORPHANS);
}

#[test]
fn linter_configs_and_the_plugins_rules_and_presets_they_name_are_used() {
    let run = check("linters");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, ONLY_THE_ORPHANS);
}

#[test]
fn repository_check_configs_and_what_they_name_are_used() {
    let run = check("repository-checks");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, ONLY_THE_ORPHANS);
}

#[test]
fn the_commands_execa_nano_spawn_and_zx_run_from_code_are_read_like_scripts() {
    let run = check("commands-in-code");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.js\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn ci_steps_deploy_commands_and_git_hooks_run_their_commands() {
    let run = check("ci-and-hooks");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.js\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
    // What an action runs and what a deploy starts are production code.
    let run = prunr("ci-and-hooks", &["check", "--production"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.js\n\nerrors: 1, warnings: 0\n"
    );
}

#[test]
fn task_runners_run_their_commands_and_package_managers_load_their_hooks() {
    let run = check("task-runners");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.js\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn wrappers_run_their_commands_and_tsx_and_bun_run_tests() {
    let run = check("script-wrappers");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.js\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn cloud_platform_handlers_functions_jobs_and_commands_are_entries() {
    let run = check("cloud-platforms");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/mastra/src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn backend_service_configs_manifests_and_conventions_name_entries_and_packages() {
    let run = check("backend-services");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/og/lib/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn vite_plugins_read_their_options_in_the_vite_config() {
    let run = check("vite-plugins");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/orphan.ts\nunused-dependency     unused-dev\n\nerrors: 2, warnings: 0\n"
    );
}

#[test]
fn auto_imported_components_and_composables_are_used_where_their_names_are() {
    let run = check("vue-auto-imports");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           src/components/UnusedCard.vue\n\
         unused-file           src/composables/unused.ts\n\
         unused-dependency     unused-dev\n\
         \n\
         errors: 3, warnings: 0\n"
    );
}

#[test]
fn quasar_qwik_vike_nitro_wxt_solid_and_nuxt_i18n_files_are_entries_by_convention() {
    let run = check("web-frameworks");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/nitro/server/lib/orphan.ts\n\
         unused-dependency     unused-dev\n\
         \n\
         errors: 2, warnings: 0\n"
    );
}

#[test]
fn a_registered_custom_element_is_used_and_stencil_components_are_entries() {
    let run = check("web-components");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/stencil/src/components/my-button/orphan.ts\n\
         unused-export         packages/components/src/my-element.ts: unusedHelper\n\
         unused-dependency     unused-dev\n\
         \n\
         errors: 3, warnings: 0\n"
    );
}

#[test]
fn ember_and_marko_files_are_entries_and_svelte_package_maps_its_build_to_src_lib() {
    let run = check("ember-marko-svelte-package");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.stdout,
        "unused-file           packages/ember-app/app/utils/orphan.js\n\
         unused-dependency     unused-dev\n\
         unused-dependency     unused-taglib (packages/marko-app)\n\
         \n\
         errors: 3, warnings: 0\n"
    );
}

#[test]
fn watch_checks_again_after_each_change_until_prunr_json_is_gone() {
    use std::io::{BufRead, BufReader};
    let dir = copy("clean");
    let mut child = Command::new(env!("CARGO_BIN_EXE_prunr"))
        .args(["check", "--watch"])
        .current_dir(dir.path())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut next_line = || lines.next().unwrap().unwrap();
    assert_eq!(next_line(), "No findings.");
    std::fs::write(dir.path().join("orphan.js"), "module.exports = 1;\n").unwrap();
    assert_eq!(next_line(), "");
    assert_eq!(next_line(), "unused-file           orphan.js");
    assert_eq!(next_line(), "");
    assert_eq!(next_line(), "errors: 1, warnings: 0");
    std::fs::write(dir.path().join("prunr.json"), "{").unwrap();
    assert_eq!(next_line(), "");
    assert!(next_line().starts_with("error: invalid prunr.json"));
    std::fs::remove_file(dir.path().join("prunr.json")).unwrap();
    assert!(child.wait().unwrap().success());
}

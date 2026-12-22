//! `modmap` run against the projects in `tests/fixtures/`, one per kind of project.

use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// A copy of the fixture `name`, to write to.
fn copy(name: &str) -> tempfile::TempDir {
    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            match entry.file_type().unwrap().is_dir() {
                true => copy_dir(&entry.path(), &target),
                false => {
                    std::fs::copy(entry.path(), target).unwrap();
                }
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture(name), dir.path());
    dir
}

/// The exit code, standard output and standard error of `modmap <args>` in `root`.
fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = modmap::cli::run(&args, root, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn read(root: &Path, file: &str) -> String {
    std::fs::read_to_string(root.join(file)).unwrap()
}

const COMMONJS_API: &str = r#"flowchart LR
  subgraph s0["src"]
    n0["config.js"]
    n3["index.js"]
  end
  subgraph s1["src/db"]
    n1["index.js"]
    n2["models.js"]
  end
  subgraph s2["src/routes"]
    n4["orders.js"]
    n5["users.js"]
  end
  subgraph s3["src/services"]
    n6["mailer.js"]
    n7["templates.js"]
  end
  n1 --> n0
  n1 --> n2
  n2 --> n1
  n3 --> n0
  n3 --> n4
  n3 --> n5
  n4 --> n2
  n4 --> n6
  n5 --> n2
  n6 --> n0
  n6 --> n7
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n1,n2 cycle
  linkStyle 1,2 stroke:#cf222e,stroke-width:2px
"#;

#[test]
fn the_diagram_of_a_commonjs_api_is_written_between_the_markers() {
    let dir = copy("commonjs-api");
    let (code, out, err) = run(dir.path(), &[]);
    assert_eq!(out, "Updated README.md:3\n");
    assert_eq!(err, "");
    assert_eq!(code, 0);
    assert_eq!(
        read(dir.path(), "README.md"),
        format!(
            "# commonjs-api\n\n<!-- sugomi:map:start -->\n```mermaid\n{COMMONJS_API}```\n\
             <!-- sugomi:map:end -->\n"
        )
    );
    let (code, out, _) = run(dir.path(), &[]);
    assert_eq!(out, "The diagram is up to date.\n");
    assert_eq!(code, 0);
}

#[test]
fn check_fails_when_a_diagram_is_not_the_graph_of_the_code() {
    let dir = copy("commonjs-api");
    let (code, out, _) = run(dir.path(), &["--check"]);
    assert_eq!(
        out,
        "Stale: README.md:3\n\n1 of 1 diagram is stale: run sugomi map to redraw it\n"
    );
    assert_eq!(code, 1);
    let (code, out, _) = run(dir.path(), &["--check", "--github"]);
    assert_eq!(
        out,
        "::error file=README.md,line=3,title=stale diagram::This diagram is not the module \
         graph of the code: run npx sugomi map to redraw it\n\
         1 of 1 diagram is stale: run sugomi map to redraw it\n"
    );
    assert_eq!(code, 1);
    run(dir.path(), &[]);
    let (code, out, _) = run(dir.path(), &["--check"]);
    assert_eq!(out, "The diagram is up to date.\n");
    assert_eq!(code, 0);
    assert_eq!(
        read(dir.path(), "README.md").matches("flowchart").count(),
        1
    );
}

const ESM_TYPESCRIPT: &str = r#"flowchart LR
  subgraph s0["src"]
    n0["app.ts"]
    n1["config.ts"]
    n5["main.ts"]
    n6["report.ts"]
  end
  subgraph s1["src/db"]
    n2["client.ts"]
    n3["types.ts"]
  end
  subgraph s2["src/legacy"]
    n4["escape.cjs"]
  end
  p0{{"postgres"}}
  n0 -.-> n1
  n0 --> n2
  n2 -.-> n3
  n2 --> n4
  n5 --> n0
  n5 -.-> n1
  n5 --> n6
  n6 --> n2
  n2 --> p0
"#;

#[test]
fn print_draws_a_folder_with_the_options_as_flags() {
    let (code, out, err) = run(&fixture("esm-typescript"), &["--print", "--packages"]);
    assert_eq!(out, ESM_TYPESCRIPT);
    assert_eq!(err, "");
    assert_eq!(code, 0);
    let (code, out, _) = run(
        &fixture("esm-typescript"),
        &[
            "--print",
            "src",
            "--depth",
            "1",
            "--include",
            "db/**",
            "--exclude",
            "*.cjs",
        ],
    );
    assert_eq!(out, "flowchart LR\n  n0[\"db/\"]\n");
    assert_eq!(code, 0);
    let (code, out, _) = run(&fixture("commonjs-api"), &["--print", "--files", "--tests"]);
    assert!(out.contains("subgraph s4[\"test\"]"), "{out}");
    assert_eq!(code, 0);
}

#[test]
fn print_draws_the_neighbours_of_a_file_in_dot() {
    let (code, out, err) = run(
        &fixture("esm-typescript"),
        &[
            "--print",
            "src",
            "--focus",
            "db/client.ts",
            "--format",
            "dot",
        ],
    );
    assert!(out.starts_with("digraph {\n"), "{out}");
    assert!(out.contains("[label=\"client.ts\"]"), "{out}");
    assert!(out.contains("[label=\"report.ts\"]"), "{out}");
    assert!(!out.contains("[label=\"main.ts\"]"), "{out}");
    assert_eq!(err, "");
    assert_eq!(code, 0);
}

#[test]
fn without_a_diagram_in_the_docs_it_prints_one_and_says_how_to_keep_it() {
    let (code, out, err) = run(&fixture("esm-typescript"), &[]);
    assert_eq!(
        out,
        ESM_TYPESCRIPT
            .replace("  p0{{\"postgres\"}}\n", "")
            .replace("  n2 --> p0\n", "")
    );
    assert_eq!(
        err,
        "sugomi map: no diagram in the Markdown files here, so this is the one of the project. \
         To keep it in a file, write <!-- sugomi:map:start --> and <!-- sugomi:map:end --> in it, on \
         lines of their own, and run sugomi map again.\n"
    );
    assert_eq!(code, 0);
    let (code, out, err) = run(&fixture("esm-typescript"), &["--check"]);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "sugomi map: no diagram to check: no Markdown file here has <!-- sugomi:map:start -->\n"
    );
    assert_eq!(code, 2);
}

#[test]
fn a_diagram_draws_the_folder_of_its_file_or_the_path_from_it() {
    let dir = copy("monorepo");
    let (code, out, _) = run(dir.path(), &["--check"]);
    assert!(
        out.ends_with("\n2 of 2 diagrams are stale: run sugomi map to redraw it\n"),
        "{out}"
    );
    assert_eq!(code, 1);
    let (code, out, _) = run(dir.path(), &[]);
    assert_eq!(
        out,
        "Updated apps/web/README.md:3\nUpdated docs/architecture.md:3\n"
    );
    assert_eq!(code, 0);
    let (code, out, _) = run(dir.path(), &["--check"]);
    assert_eq!(out, "The 2 diagrams are up to date.\n");
    assert_eq!(code, 0);
    assert!(read(dir.path(), "apps/web/README.md").contains(
        "```mermaid\nflowchart LR\n  subgraph s0[\"src\"]\n    n0[\"App.jsx\"]\n    \
         n1[\"main.jsx\"]\n  end\n  n1 --> n0\n```\n"
    ));
    assert!(read(dir.path(), "docs/architecture.md").contains(
        "```mermaid\nflowchart LR\n  subgraph s0[\"apps\"]\n    n0[\"api/\"]\n    \
         n1[\"web/\"]\n  end\n  subgraph s1[\"packages\"]\n    n2[\"shared/\"]\n  end\n  \
         n0 --> n2\n  n1 --> n2\n```\n"
    ));
    std::fs::write(dir.path().join("apps/web/src/Footer.jsx"), "").unwrap();
    let architecture = read(dir.path(), "docs/architecture.md");
    let (_, out, _) = run(dir.path(), &[]);
    assert_eq!(out, "Updated apps/web/README.md:3\n");
    assert_eq!(read(dir.path(), "docs/architecture.md"), architecture);
}

#[test]
fn only_the_markdown_files_named_are_drawn() {
    let dir = copy("monorepo");
    let (code, out, _) = run(dir.path(), &["docs/architecture.md"]);
    assert_eq!(out, "Updated docs/architecture.md:3\n");
    assert_eq!(code, 0);
    assert!(!read(dir.path(), "apps/web/README.md").contains("flowchart"));
    let (code, _, err) = run(dir.path(), &["package.json"]);
    assert_eq!(
        err,
        "sugomi map: no diagram to draw: package.json has no <!-- sugomi:map:start -->\n"
    );
    assert_eq!(code, 2);
    let (code, _, err) = run(dir.path(), &["nope.md"]);
    assert!(
        err.starts_with("sugomi map: cannot read nope.md: "),
        "{err}"
    );
    assert_eq!(code, 2);
}

#[test]
fn a_wrong_diagram_says_its_file_and_line_and_nothing_is_written() {
    let dir = copy("monorepo");
    std::fs::write(
        dir.path().join("docs/architecture.md"),
        "<!-- sugomi:map:start --depth 0 -->\n<!-- sugomi:map:end -->\n",
    )
    .unwrap();
    let (code, out, err) = run(dir.path(), &[]);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "sugomi map: docs/architecture.md: line 1: --depth must be a whole number from 1: 0\n"
    );
    assert_eq!(code, 2);
    assert!(!read(dir.path(), "apps/web/README.md").contains("flowchart"));
    for (path, error) in [
        ("../..", "../.. is outside the project"),
        ("nope", "docs/nope is no folder"),
        ("../package.json", "package.json is no folder"),
    ] {
        std::fs::write(
            dir.path().join("docs/architecture.md"),
            format!("<!-- sugomi:map:start {path} -->\n<!-- sugomi:map:end -->\n"),
        )
        .unwrap();
        let (code, _, err) = run(dir.path(), &["docs/architecture.md"]);
        assert_eq!(
            err,
            format!("sugomi map: docs/architecture.md: line 1: {error}\n")
        );
        assert_eq!(code, 2);
    }
}

#[test]
fn a_file_that_cannot_be_written_is_an_error() {
    let dir = copy("commonjs-api");
    let readme = dir.path().join("README.md");
    let mut permissions = std::fs::metadata(&readme).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&readme, permissions).unwrap();
    let (code, out, err) = run(dir.path(), &[]);
    assert_eq!(out, "");
    assert!(
        err.starts_with("sugomi map: cannot write README.md: "),
        "{err}"
    );
    assert_eq!(code, 2);
}

#[test]
fn a_file_that_does_not_parse_and_an_import_of_no_file_are_warned_about() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("a.js"),
        "require('./b');\nrequire('./gone');",
    )
    .unwrap();
    std::fs::write(dir.path().join("b.js"), "const = 1;").unwrap();
    let (code, out, err) = run(dir.path(), &["--print"]);
    assert_eq!(
        out,
        "flowchart LR\n  n0[\"a.js\"]\n  n1[\"b.js\"]\n  n0 --> n1\n"
    );
    let lines: Vec<&str> = err.lines().collect();
    assert!(
        lines[0].starts_with("sugomi map: skipped b.js, which does not parse: "),
        "{err}"
    );
    assert_eq!(
        lines[1],
        "sugomi map: a.js imports ./gone, which is no file"
    );
    assert_eq!(code, 0);
    let (code, _, err) = run(dir.path(), &["--print", "--include", "*.ts"]);
    assert_eq!(err.lines().last(), Some("sugomi map: no module to draw"));
    assert_eq!(code, 2);
}

#[test]
fn a_wrong_argument_prints_the_usage() {
    for args in [
        &["--nope"][..],
        &["--depth", "1"],
        &["--github"],
        &["--version"],
    ] {
        let (code, out, err) = run(&fixture("monorepo"), args);
        assert_eq!(out, "");
        assert_eq!(err, format!("{}\n", modmap::cli::USAGE), "{args:?}");
        assert_eq!(code, 2);
    }
}

#[test]
fn a_wrong_option_says_what_is_wrong() {
    let (code, _, err) = run(&fixture("monorepo"), &["--print", "--check"]);
    assert_eq!(
        err,
        "sugomi map: unknown option --check: sugomi map knows --depth, --include, --exclude, --files, \
         --packages, --tests, --focus, --reaches and --format\n"
    );
    assert_eq!(code, 2);
    let (code, _, err) = run(&fixture("monorepo"), &["--print", "apps", "packages"]);
    assert_eq!(err, "sugomi map: two folders to draw: apps and packages\n");
    assert_eq!(code, 2);
}

#[test]
fn the_readme_shows_the_diagram_of_its_example() {
    let (code, out, _) = run(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &["--check", "README.md"],
    );
    assert_eq!(
        out, "The diagram is up to date.\n",
        "run modmap README.md in crates/modmap"
    );
    assert_eq!(code, 0);
}

#[test]
fn help() {
    let (code, out, _) = run(&fixture("monorepo"), &["--help"]);
    assert!(out.starts_with("sugomi map draws"), "{out}");
    assert!(out.contains(modmap::cli::USAGE));
    assert!(modmap::cli::USAGE.starts_with("usage: sugomi map "));
    assert_eq!(code, 0);
}

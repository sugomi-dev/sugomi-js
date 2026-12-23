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

/// The data an HTML page of `sugomi map` embeds, and the page.
fn page(root: &Path, args: &[&str]) -> (serde_json::Value, String) {
    let (code, out, err) = run(root, args);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let start = r#"<script type="application/json" id="sugomi-data">"#;
    let data = out.split_once(start).expect("the data").1;
    let data = data.split_once("</script>").expect("its end").0;
    (serde_json::from_str(data).expect("JSON"), out)
}

#[test]
fn html_is_one_page_with_the_graph_its_cycles_and_the_imports_the_layers_forbid() {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "sugomi.json",
        r#"{ "layers": { "forbid": [{ "id": "pure", "from": "src/domain", "to": "src/service", "why": "the domain is pure" }] } }"#,
    );
    write("src/domain/d.ts", "import '../service/s';");
    write(
        "src/service/s.ts",
        "import '../repo/r';\nimport type { T } from '../domain/t';\nimport 'lodash';",
    );
    write("src/repo/r.ts", "import '../service/s';");
    write("src/domain/t.ts", "export type T = 1;");

    let (data, html) = page(
        dir.path(),
        &["--print", "src", "--files", "--format", "html"],
    );
    assert!(html.starts_with("<!DOCTYPE html>\n"), "{html}");
    assert!(html.ends_with("</html>\n"), "{html}");
    // One file that works offline: Mermaid is in it, and the rest fetches nothing.
    let (own, mermaid) = html
        .split_once(r#"<script id="mermaid-lib">"#)
        .expect("Mermaid in the page");
    let (mermaid, rest) = mermaid.split_once("</script>").expect("its end");
    assert!(mermaid.len() > 1_000_000, "the whole of Mermaid");
    let own = format!("{own}{rest}");
    for fetch in ["src=", "href=", "url(", "@import", "<link", "fetch("] {
        assert!(!own.contains(fetch), "{fetch}: {own}");
    }
    assert!(html.contains(r#"<input type="search""#), "{html}");
    // The page one shows: the numbers of the graph, zoom, a theme and the details of a file.
    for control in [
        r#"id="stats""#,
        r#"id="zoom-in""#,
        r#"id="zoom-out""#,
        r#"id="zoom-fit""#,
        r#"id="theme""#,
        r#"id="details""#,
        r#"id="legend""#,
    ] {
        assert!(html.contains(control), "{control}");
    }
    let name = |id: &serde_json::Value| {
        let nodes = data["nodes"].as_array().unwrap();
        let node = nodes.iter().find(|node| &node["id"] == id).unwrap();
        format!(
            "{}/{}",
            node["folder"].as_str().unwrap(),
            node["name"].as_str().unwrap()
        )
    };
    let nodes: Vec<(String, bool)> = (data["nodes"].as_array().unwrap().iter())
        .map(|node| (name(&node["id"]), node["red"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        nodes,
        [
            ("domain/d.ts".to_string(), false),
            ("domain/t.ts".to_string(), false),
            ("repo/r.ts".to_string(), true),
            ("service/s.ts".to_string(), true),
        ]
    );
    let edges: Vec<String> = (data["edges"].as_array().unwrap().iter())
        .map(|edge| {
            format!(
                "{} -> {} typeOnly={} red={} rules={}",
                name(&edge["from"]),
                name(&edge["to"]),
                edge["typeOnly"],
                edge["red"],
                edge["rules"]
            )
        })
        .collect();
    assert_eq!(
        edges,
        [
            r#"domain/d.ts -> service/s.ts typeOnly=false red=false rules=["pure"]"#,
            r#"repo/r.ts -> service/s.ts typeOnly=false red=true rules=[]"#,
            r#"service/s.ts -> domain/t.ts typeOnly=true red=false rules=[]"#,
            r#"service/s.ts -> repo/r.ts typeOnly=false red=true rules=[]"#,
        ]
    );
    let finding = &data["findings"][0];
    assert_eq!(data["findings"].as_array().unwrap().len(), 1);
    assert_eq!(
        (
            &finding["file"],
            &finding["line"],
            &finding["rule"],
            &finding["message"],
            &finding["why"]
        ),
        (
            &serde_json::json!("src/domain/d.ts"),
            &serde_json::json!(1),
            &serde_json::json!("pure"),
            &serde_json::json!("imports src/service/s.ts"),
            &serde_json::json!("the domain is pure"),
        )
    );
    assert_eq!(name(&finding["node"]), "domain/d.ts");

    // Folders as nodes: the edge between them carries the rule of the imports it stands for.
    let (data, _) = page(dir.path(), &["--print", "--depth", "2", "--format", "html"]);
    let edge = (data["edges"].as_array().unwrap().iter())
        .find(|edge| edge["rules"] == serde_json::json!(["pure"]))
        .expect("the forbidden edge");
    assert_eq!(edge["red"], false);
    assert_eq!(data["findings"][0]["node"], edge["from"]);

    // A folder: a finding of a file outside it is listed on no node, and packages are nodes.
    let (data, _) = page(
        dir.path(),
        &["--print", "src/service", "--packages", "--format", "html"],
    );
    assert_eq!(data["findings"][0]["node"], serde_json::Value::Null);
    assert_eq!(data["packages"][0]["name"], "lodash");
}

#[test]
fn html_marks_only_the_import_a_finding_blames_when_two_share_a_line() {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "sugomi.json",
        r#"{ "layers": { "forbid": [{ "id": "pure", "from": "src/domain", "to": "src/service" }] } }"#,
    );
    write("src/domain/d.ts", "import '../service/s'; import './t';");
    write("src/domain/t.ts", "export const t = 1;");
    write("src/service/s.ts", "export const s = 1;");

    let (data, _) = page(
        dir.path(),
        &["--print", "src", "--files", "--format", "html"],
    );
    let name = |id: &serde_json::Value| {
        let nodes = data["nodes"].as_array().unwrap();
        let node = nodes.iter().find(|node| &node["id"] == id).unwrap();
        node["name"].as_str().unwrap().to_string()
    };
    let edges: Vec<String> = (data["edges"].as_array().unwrap().iter())
        .map(|edge| {
            format!(
                "{} -> {} {}",
                name(&edge["from"]),
                name(&edge["to"]),
                edge["rules"]
            )
        })
        .collect();
    assert_eq!(edges, ["d.ts -> t.ts []", r#"d.ts -> s.ts ["pure"]"#]);
}

#[test]
fn html_without_layers_has_no_findings_and_a_broken_layers_section_is_an_error() {
    let (data, _) = page(&fixture("esm-typescript"), &["--print", "--format", "html"]);
    assert_eq!(data["findings"], serde_json::json!([]));
    assert!(!data["nodes"].as_array().unwrap().is_empty());

    let dir = copy("esm-typescript");
    std::fs::write(
        dir.path().join("sugomi.json"),
        r#"{ "layers": { "order": 1 } }"#,
    )
    .unwrap();
    let (code, _, err) = run(dir.path(), &["--print", "--format", "html"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("sugomi map: invalid sugomi.json: layers: "),
        "{err}"
    );
}

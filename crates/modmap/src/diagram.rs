//! The Mermaid diagram of a module graph: a node per file, or per folder when the files are too
//! many to read, with the cycles in red.

use std::collections::{BTreeMap, BTreeSet};

use sugomi_core::cycles::cyclic;
use sugomi_core::findings::Finding;
use sugomi_core::graph::Graph;

use crate::options::{Format, Options};

/// The most nodes a diagram has before its files are drawn as folders.
pub const MOST_NODES: usize = 30;

/// The diagram of `graph` as `options` say, with paths relative to the graph's root. An HTML
/// page also lists `findings`, of files `prefix` (the folder of the graph, with its `/`) leads
/// to, and marks the imports they blame. Fails when no module is left to draw.
pub fn diagram(
    graph: &Graph,
    options: &Options,
    findings: &[Finding],
    prefix: &str,
) -> Result<String, String> {
    // The rules each import breaks, by the file that makes it and the file it names: a line
    // can hold more than one import.
    let mut blamed: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    for finding in findings {
        let file = finding.file.strip_prefix(prefix);
        let import = (finding.import.as_deref()).and_then(|import| import.strip_prefix(prefix));
        if let (Some(file), Some(import)) = (file, import) {
            blamed
                .entry((file, import))
                .or_default()
                .insert(&finding.rule);
        }
    }
    let include = globs(&options.include);
    let exclude = globs(&options.exclude);
    let files: BTreeSet<&str> = graph
        .modules
        .keys()
        .map(String::as_str)
        .filter(|file| {
            (options.tests || !sugomi_core::source::is_test(file))
                && (options.include.is_empty() || include.is_match(file))
                && !exclude.is_match(file)
        })
        .collect();
    let files = narrow(graph, files, options)?;
    if files.is_empty() {
        return Err("no module to draw".to_string());
    }
    let level = match (options.files, options.depth) {
        (true, _) => None,
        (false, Some(depth)) => Some(Level { base: 0, depth }),
        (false, None) => readable(&files),
    };
    let node = |file: &str| group(file, level);

    // The imports between the files drawn, as edges between their nodes; an edge brings only
    // types when every import it stands for does.
    let mut edges: BTreeMap<(String, String), bool> = BTreeMap::new();
    let mut rules: BTreeMap<(String, String), BTreeSet<&str>> = BTreeMap::new();
    let mut runtime: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for file in &files {
        let module = &graph.modules[*file];
        let targets = runtime.entry(file).or_default();
        for (target, &type_only) in &module.imports {
            let Some(target) = files.get(target.as_str()) else {
                continue;
            };
            if !type_only {
                targets.insert(target);
            }
            let (from, to) = (node(file), node(target));
            if from != to {
                let broken = blamed.get(&(*file, *target)).into_iter().flatten();
                rules
                    .entry((from.clone(), to.clone()))
                    .or_default()
                    .extend(broken);
                *edges.entry((from, to)).or_insert(type_only) &= type_only;
            }
        }
    }
    let nodes: BTreeSet<String> = files.iter().map(|file| node(file)).collect();
    let id: BTreeMap<&str, String> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.as_str(), format!("n{index}")))
        .collect();

    // A node is red when it is on a cycle, or holds one; an edge, when it is on one.
    let mut between: BTreeMap<&str, BTreeSet<&str>> = nodes
        .iter()
        .map(|node| (node.as_str(), BTreeSet::new()))
        .collect();
    for ((from, to), type_only) in &edges {
        if !type_only {
            between.get_mut(from.as_str()).expect("a node").insert(to);
        }
    }
    let cycle_of: BTreeMap<&str, usize> = cyclic(&between)
        .into_iter()
        .enumerate()
        .flat_map(|(index, group)| group.into_iter().map(move |node| (node, index)))
        .collect();
    let mut red: BTreeSet<String> = cycle_of.keys().map(|node| node.to_string()).collect();
    for group in cyclic(&runtime) {
        red.extend(group.iter().map(|file| node(file)));
    }

    // Each node in a subgraph of its parent folder, named by what is left of its path.
    let mut folders: BTreeMap<&str, Vec<Node>> = BTreeMap::new();
    for node in &nodes {
        let path = node.strip_suffix('/').unwrap_or(node);
        let (folder, name) = match path.rsplit_once('/') {
            Some((folder, _)) => (folder, &node[folder.len() + 1..]),
            None => ("", node.as_str()),
        };
        folders.entry(folder).or_default().push(Node {
            id: id[node.as_str()].clone(),
            name: name.to_string(),
        });
    }
    let packages: BTreeSet<(String, &str)> = match options.packages {
        true => files
            .iter()
            .flat_map(|file| {
                let from = node(file);
                graph.modules[*file]
                    .packages
                    .iter()
                    .map(move |package| (from.clone(), package.as_str()))
            })
            .collect(),
        false => BTreeSet::new(),
    };
    let names: BTreeSet<&str> = packages.iter().map(|(_, package)| *package).collect();
    let package_id: BTreeMap<&str, String> = names
        .iter()
        .enumerate()
        .map(|(index, package)| (*package, format!("p{index}")))
        .collect();
    let mut arrows: Vec<Arrow> = edges
        .iter()
        .map(|((from, to), &type_only)| {
            let cycle = cycle_of.get(from.as_str());
            Arrow {
                from: id[from.as_str()].clone(),
                to: id[to.as_str()].clone(),
                type_only,
                red: !type_only && cycle.is_some() && cycle == cycle_of.get(to.as_str()),
                rules: rules[&(from.clone(), to.clone())]
                    .iter()
                    .map(|rule| rule.to_string())
                    .collect(),
            }
        })
        .collect();
    arrows.extend(packages.iter().map(|(from, package)| Arrow {
        from: id[from.as_str()].clone(),
        to: package_id[package].clone(),
        type_only: false,
        red: false,
        rules: Vec::new(),
    }));
    // Each finding on the node of its file, when the file is drawn.
    let findings: Vec<Located> = (findings.iter())
        .map(|finding| Located {
            node: (finding.file.strip_prefix(prefix))
                .and_then(|file| files.get(file))
                .map(|file| id[node(file).as_str()].clone()),
            finding,
        })
        .collect();
    let drawing = Drawing {
        folders,
        packages: package_id
            .into_iter()
            .map(|(package, id)| Node {
                id,
                name: package.to_string(),
            })
            .collect(),
        arrows,
        red: nodes
            .iter()
            .filter(|node| red.contains(*node))
            .map(|node| id[node.as_str()].clone())
            .collect(),
        findings,
    };
    Ok(match options.format {
        Format::Mermaid => mermaid(&drawing),
        Format::Dot => dot(&drawing),
        Format::Html => crate::page::page(&drawing),
    })
}

/// A node of a diagram: its id and what it says.
pub(crate) struct Node {
    pub id: String,
    pub name: String,
}

/// An import between two nodes, or of a package.
pub(crate) struct Arrow {
    pub from: String,
    pub to: String,
    /// It brings only types.
    pub type_only: bool,
    /// It is on a cycle.
    pub red: bool,
    /// The rules of the findings that blame an import it stands for.
    pub rules: Vec<String>,
}

/// A finding, and the id of the node of its file when the file is drawn.
pub(crate) struct Located<'a> {
    pub finding: &'a Finding,
    pub node: Option<String>,
}

/// What a diagram shows, in any format.
pub(crate) struct Drawing<'a> {
    /// The nodes in each folder, `""` for those in none.
    pub folders: BTreeMap<&'a str, Vec<Node>>,
    pub packages: Vec<Node>,
    /// The imports between nodes, then those of packages.
    pub arrows: Vec<Arrow>,
    /// The ids of the nodes on a cycle, or that hold one.
    pub red: Vec<String>,
    /// The findings to list, in an HTML page.
    pub findings: Vec<Located<'a>>,
}

/// The Mermaid flowchart of a drawing.
fn mermaid(drawing: &Drawing) -> String {
    let mut out = String::from("flowchart LR\n");
    let mut subgraphs = 0;
    for (folder, nodes) in &drawing.folders {
        let indent = match folder.is_empty() {
            true => "  ",
            false => {
                out += &format!("  subgraph s{subgraphs}[\"{folder}\"]\n");
                subgraphs += 1;
                "    "
            }
        };
        for Node { id, name } in nodes {
            out += &format!("{indent}{id}[\"{name}\"]\n");
        }
        if !folder.is_empty() {
            out += "  end\n";
        }
    }
    for Node { id, name } in &drawing.packages {
        out += &format!("  {id}{{{{\"{name}\"}}}}\n");
    }
    let mut red_edges = Vec::new();
    for (index, arrow) in drawing.arrows.iter().enumerate() {
        let line = match arrow.type_only {
            true => "-.->",
            false => "-->",
        };
        out += &format!("  {} {line} {}\n", arrow.from, arrow.to);
        if arrow.red {
            red_edges.push(index.to_string());
        }
    }
    if !drawing.red.is_empty() {
        out += &format!(
            "  classDef cycle {RED}\n  class {} cycle\n",
            drawing.red.join(",")
        );
    }
    if !red_edges.is_empty() {
        out += &format!("  linkStyle {} {RED}\n", red_edges.join(","));
    }
    out
}

/// The Graphviz digraph of a drawing, with a cluster for each folder.
fn dot(drawing: &Drawing) -> String {
    let mut out = String::from("digraph {\n  rankdir=LR\n  node [shape=box]\n");
    let red = |id: &str| match drawing.red.iter().any(|red| red == id) {
        true => format!(", {DOT_RED}"),
        false => String::new(),
    };
    let mut clusters = 0;
    for (folder, nodes) in &drawing.folders {
        let indent = match folder.is_empty() {
            true => "  ",
            false => {
                out += &format!("  subgraph cluster_{clusters} {{\n    label=\"{folder}\"\n");
                clusters += 1;
                "    "
            }
        };
        for Node { id, name } in nodes {
            out += &format!("{indent}{id} [label=\"{name}\"{}]\n", red(id));
        }
        if !folder.is_empty() {
            out += "  }\n";
        }
    }
    for Node { id, name } in &drawing.packages {
        out += &format!("  {id} [label=\"{name}\", shape=hexagon]\n");
    }
    for arrow in &drawing.arrows {
        let style = match (arrow.type_only, arrow.red) {
            (true, _) => " [style=dashed]".to_string(),
            (false, true) => format!(" [{DOT_RED}]"),
            (false, false) => String::new(),
        };
        out += &format!("  {} -> {}{style}\n", arrow.from, arrow.to);
    }
    out + "}\n"
}

/// How cycles are drawn in Graphviz: in red, thicker.
const DOT_RED: &str = "color=\"#cf222e\", penwidth=2";

/// `files` narrowed by `--focus` and `--reaches`, to those both keep. Fails when a path given
/// names no file.
fn narrow<'a>(
    graph: &Graph,
    files: BTreeSet<&'a str>,
    options: &Options,
) -> Result<BTreeSet<&'a str>, String> {
    // The imports between the files, types and all.
    let targets: BTreeMap<&str, BTreeSet<&str>> = files
        .iter()
        .map(|file| {
            let imports = graph.modules[*file].imports.keys();
            let imports = imports.filter_map(|target| files.get(target.as_str()).copied());
            (*file, imports.collect())
        })
        .collect();
    let mut kept = files.clone();
    if !options.focus.is_empty() {
        let given = named(&files, &options.focus, "--focus")?;
        kept.retain(|file| {
            given.contains(file)
                || !targets[file].is_disjoint(&given)
                || given.iter().any(|given| targets[given].contains(file))
        });
    }
    if !options.reaches.is_empty() {
        let given = named(&files, &options.reaches, "--reaches")?;
        let mut reach = given.clone();
        let mut todo: Vec<&str> = given.into_iter().collect();
        while let Some(target) = todo.pop() {
            for (file, imports) in &targets {
                if imports.contains(target) && reach.insert(file) {
                    todo.push(file);
                }
            }
        }
        kept.retain(|file| reach.contains(file));
    }
    Ok(kept)
}

/// The files of `files` that `paths` name, each a file or a folder that holds them. Fails when
/// a path of `flag` names none.
fn named<'a>(
    files: &BTreeSet<&'a str>,
    paths: &[String],
    flag: &str,
) -> Result<BTreeSet<&'a str>, String> {
    let mut named = BTreeSet::new();
    for path in paths {
        let found: Vec<&str> = files
            .iter()
            .copied()
            .filter(|file| {
                file.strip_prefix(path.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
            .collect();
        if found.is_empty() {
            return Err(format!("{flag} {path} matches no module drawn"));
        }
        named.extend(found);
    }
    Ok(named)
}

/// How cycles are drawn: in red, thicker.
const RED: &str = "stroke:#cf222e,stroke-width:2px";

/// The level files are grouped at: `depth` folders below the `base` first ones.
#[derive(Clone, Copy)]
struct Level {
    base: usize,
    depth: usize,
}

/// The node of `file`: the file, or its folder `level` levels down. A file above the level is
/// its own node.
fn group(file: &str, level: Option<Level>) -> String {
    let folders: Vec<&str> = file.split('/').collect();
    let folders = &folders[..folders.len() - 1];
    match level {
        Some(Level { base, depth }) if folders.len() > base => {
            let take = folders.len().min(base + depth);
            format!("{}/", folders[..take].join("/"))
        }
        _ => file.to_string(),
    }
}

/// The level that keeps a diagram of `files` readable: a node per file when they are few, else
/// the deepest level of folders with no more than `MOST_NODES` nodes, counted below the folders
/// all files share.
fn readable(files: &BTreeSet<&str>) -> Option<Level> {
    if files.len() <= MOST_NODES {
        return None;
    }
    let folders = |file: &&str| file.split('/').count() - 1;
    let first = *files.first().expect("files to draw");
    let base = (0..folders(&first))
        .take_while(|&level| {
            let prefix: Vec<&str> = first.split('/').take(level + 1).collect();
            files.iter().all(|file| {
                folders(file) > level && file.split('/').take(level + 1).eq(prefix.iter().copied())
            })
        })
        .count();
    let deepest = files.iter().map(folders).max().expect("files to draw") - base;
    let level = (1..=deepest)
        .rev()
        .map(|depth| Level { base, depth })
        .find(|&level| {
            let nodes: BTreeSet<String> =
                files.iter().map(|file| group(file, Some(level))).collect();
            nodes.len() <= MOST_NODES
        });
    Some(level.unwrap_or(Level { base, depth: 1 }))
}

/// The globs of an option, where `*` stops at a `/`. They are checked when read.
fn globs(globs: &[String]) -> globset::GlobSet {
    let mut set = globset::GlobSetBuilder::new();
    for glob in globs {
        let glob = globset::GlobBuilder::new(glob)
            .literal_separator(true)
            .build()
            .expect("the options checked their globs");
        set.add(glob);
    }
    set.build().expect("globs that each build build together")
}

#[cfg(test)]
mod tests {
    use sugomi_core::graph::Module;

    use super::*;

    /// A graph of `(file, imports)`, where an import that starts with `type:` brings only types
    /// and one that starts with `pkg:` is a package.
    fn graph(modules: &[(&str, &[&str])]) -> Graph {
        let mut graph = Graph::default();
        for (file, imports) in modules {
            let mut module = Module::default();
            for import in *imports {
                if let Some(package) = import.strip_prefix("pkg:") {
                    module.packages.insert(package.to_string());
                } else if let Some(target) = import.strip_prefix("type:") {
                    module.imports.insert(target.to_string(), true);
                } else {
                    module.imports.insert(import.to_string(), false);
                }
            }
            graph.modules.insert(file.to_string(), module);
        }
        graph
    }

    fn app() -> Graph {
        graph(&[
            ("index.js", &["api/users.js", "lib/db.js", "pkg:express"]),
            (
                "api/users.js",
                &["lib/db.js", "type:api/types.ts", "pkg:zod"],
            ),
            ("api/types.ts", &[]),
            ("lib/db.js", &["lib/log.js", "pkg:pg"]),
            ("lib/log.js", &["lib/db.js"]),
            ("test/db.test.js", &["lib/db.js"]),
            ("api/users.spec.js", &["api/users.js"]),
        ])
    }

    fn draw(graph: &Graph, words: &str) -> Result<String, String> {
        diagram(
            graph,
            &Options::from_args(words.split_whitespace()).unwrap(),
            &[],
            "",
        )
    }

    #[test]
    fn a_few_files_are_a_node_each_in_their_folder_without_the_tests() {
        assert_eq!(
            draw(&app(), ""),
            Ok("\
flowchart LR
  n2[\"index.js\"]
  subgraph s0[\"api\"]
    n0[\"types.ts\"]
    n1[\"users.js\"]
  end
  subgraph s1[\"lib\"]
    n3[\"db.js\"]
    n4[\"log.js\"]
  end
  n1 -.-> n0
  n1 --> n3
  n2 --> n1
  n2 --> n3
  n3 --> n4
  n4 --> n3
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n3,n4 cycle
  linkStyle 4,5 stroke:#cf222e,stroke-width:2px
"
            .to_string())
        );
    }

    #[test]
    fn a_depth_draws_folders_and_a_folder_with_a_cycle_inside_is_red() {
        assert_eq!(
            draw(&app(), "--depth 1"),
            Ok("\
flowchart LR
  n0[\"api/\"]
  n1[\"index.js\"]
  n2[\"lib/\"]
  n0 --> n2
  n1 --> n0
  n1 --> n2
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n2 cycle
"
            .to_string())
        );
    }

    #[test]
    fn a_cycle_between_folders_is_red_but_not_through_types() {
        let graph = graph(&[
            ("a/x.js", &["b/y.js"]),
            ("b/y.js", &["a/z.js"]),
            ("a/z.js", &[]),
            ("c/w.ts", &["type:a/x.js"]),
            ("a/v.ts", &["c/w.ts"]),
        ]);
        assert_eq!(
            draw(&graph, "--depth 1"),
            Ok("\
flowchart LR
  n0[\"a/\"]
  n1[\"b/\"]
  n2[\"c/\"]
  n0 --> n1
  n0 --> n2
  n1 --> n0
  n2 -.-> n0
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n0,n1 cycle
  linkStyle 0,2 stroke:#cf222e,stroke-width:2px
"
            .to_string())
        );
    }

    #[test]
    fn too_many_files_are_drawn_at_the_deepest_level_that_stays_readable() {
        let mut modules: Vec<(String, Vec<&str>)> = Vec::new();
        for folder in ["src/api/users", "src/api/orders", "src/db"] {
            for n in 0..11 {
                modules.push((format!("{folder}/f{n}.js"), vec![]));
            }
        }
        modules[0].1.push("src/db/f0.js");
        let modules: Vec<(&str, &[&str])> = modules
            .iter()
            .map(|(file, imports)| (file.as_str(), imports.as_slice()))
            .collect();
        assert_eq!(
            draw(&graph(&modules), ""),
            Ok("\
flowchart LR
  subgraph s0[\"src\"]
    n2[\"db/\"]
  end
  subgraph s1[\"src/api\"]
    n0[\"orders/\"]
    n1[\"users/\"]
  end
  n1 --> n2
"
            .to_string())
        );
        let files = draw(&graph(&modules), "--files").unwrap();
        assert_eq!(files.matches("[\"f").count(), 33, "{files}");
    }

    #[test]
    fn packages_and_tests_when_asked() {
        let drawn = draw(&app(), "--depth 1 --packages --tests").unwrap();
        assert!(drawn.contains("  n3[\"test/\"]\n"), "{drawn}");
        assert!(
            drawn.contains("  p0{{\"express\"}}\n  p1{{\"pg\"}}\n  p2{{\"zod\"}}\n"),
            "{drawn}"
        );
        assert!(
            drawn.contains("  n0 --> p2\n  n1 --> p0\n  n2 --> p1\n"),
            "{drawn}"
        );
    }

    #[test]
    fn a_folder_include_and_exclude_choose_the_files() {
        let drawn = draw(&app(), "--include lib/** --exclude **/log.js").unwrap();
        assert_eq!(
            drawn,
            "flowchart LR\n  subgraph s0[\"lib\"]\n    n0[\"db.js\"]\n  end\n"
        );
        assert_eq!(
            draw(&app(), "--include docs/**"),
            Err("no module to draw".to_string())
        );
    }

    #[test]
    fn a_focus_draws_the_files_given_and_their_neighbours() {
        assert_eq!(
            draw(&app(), "--focus api/users.js"),
            Ok("\
flowchart LR
  n2[\"index.js\"]
  subgraph s0[\"api\"]
    n0[\"types.ts\"]
    n1[\"users.js\"]
  end
  subgraph s1[\"lib\"]
    n3[\"db.js\"]
  end
  n1 -.-> n0
  n1 --> n3
  n2 --> n1
  n2 --> n3
"
            .to_string())
        );
        let folder = draw(&app(), "--focus lib/").unwrap();
        assert!(folder.contains("[\"log.js\"]"), "{folder}");
        assert!(!folder.contains("[\"types.ts\"]"), "{folder}");
    }

    #[test]
    fn reaches_draws_the_files_that_lead_to_the_ones_given_through_types_too() {
        assert_eq!(
            draw(&app(), "--reaches api/types.ts --depth 1"),
            Ok("\
flowchart LR
  n0[\"api/\"]
  n1[\"index.js\"]
  n1 --> n0
"
            .to_string())
        );
        let drawn = draw(&app(), "--reaches lib/log.js").unwrap();
        assert!(drawn.contains("[\"users.js\"]"), "{drawn}");
        assert!(!drawn.contains("[\"types.ts\"]"), "{drawn}");
    }

    #[test]
    fn focus_and_reaches_together_draw_the_files_both_keep() {
        assert_eq!(
            draw(&app(), "--focus lib --reaches api/users.js"),
            Ok("\
flowchart LR
  n1[\"index.js\"]
  subgraph s0[\"api\"]
    n0[\"users.js\"]
  end
  n1 --> n0
"
            .to_string())
        );
    }

    #[test]
    fn a_focus_or_reaches_of_no_module_is_an_error() {
        assert_eq!(
            draw(&app(), "--focus nope"),
            Err("--focus nope matches no module drawn".to_string())
        );
        assert_eq!(
            draw(&app(), "--reaches test/db.test.js"),
            Err("--reaches test/db.test.js matches no module drawn".to_string())
        );
        assert_eq!(
            draw(&app(), "--focus lib/log.js --reaches api/types.ts"),
            Err("no module to draw".to_string())
        );
    }

    #[test]
    fn dot_draws_the_same_graph_for_graphviz() {
        assert_eq!(
            draw(&app(), "--format dot --packages"),
            Ok("\
digraph {
  rankdir=LR
  node [shape=box]
  n2 [label=\"index.js\"]
  subgraph cluster_0 {
    label=\"api\"
    n0 [label=\"types.ts\"]
    n1 [label=\"users.js\"]
  }
  subgraph cluster_1 {
    label=\"lib\"
    n3 [label=\"db.js\", color=\"#cf222e\", penwidth=2]
    n4 [label=\"log.js\", color=\"#cf222e\", penwidth=2]
  }
  p0 [label=\"express\", shape=hexagon]
  p1 [label=\"pg\", shape=hexagon]
  p2 [label=\"zod\", shape=hexagon]
  n1 -> n0 [style=dashed]
  n1 -> n3
  n2 -> n1
  n2 -> n3
  n3 -> n4 [color=\"#cf222e\", penwidth=2]
  n4 -> n3 [color=\"#cf222e\", penwidth=2]
  n1 -> p2
  n2 -> p0
  n3 -> p1
}
"
            .to_string())
        );
    }

    #[test]
    fn a_module_without_imports_still_has_a_node() {
        assert_eq!(
            draw(&graph(&[("index.js", &[])]), ""),
            Ok("flowchart LR\n  n0[\"index.js\"]\n".to_string())
        );
    }
}

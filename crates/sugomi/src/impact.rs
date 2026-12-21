//! `sugomi impact <path> --to <path>`: what moving a file, a folder or the folders a glob
//! matches would change, and with `--apply`, the move itself. An editor moves a file and
//! rewrites its imports; it says nothing about whether the architecture lets the file be there,
//! or whether the move puts an import across a boundary. And it cannot rewrite an import
//! written by package name or by alias, which this does.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use serde_json::json;
use sugomi_core::graph::Graph;
use sugomi_core::resolve::{Resolver, Target};

use crate::rules::Rules;

pub const USAGE: &str =
    "usage: sugomi impact <path> --to <path> [--apply [--force]] [--json] | sugomi impact --help";

const HELP: &str = "sugomi impact says what moving a file, a folder, or the folders a glob \
matches would change: the rules that would start and stop applying to it, the files that import \
it and which of their imports would newly cross a boundary, the imports to rewrite, and the files \
that import a module named only at runtime, which may be one of these. A spec beside a file goes \
with it, renamed as it is.

  <path>       a file, a folder or a glob of folders, from the root of the project
  --to <path>  where it goes: a path from the root; for a folder or a glob, a path that starts \
with `.` is a step from each folder it matches (`../calcs`)
  --apply      move it: git mv, then rewrite every import of what moved, those written by \
package name or by alias included, and remove the folders it empties. It refuses, and changes \
nothing, when the working tree has changes, a file would land on another, or an import cannot be \
rewritten
  --force      move it even though some files import a module named only at runtime
  --json       the report as JSON

Exit code: 0 when it reports or moves, 2 when it refuses or on an error.";

/// What the arguments ask for.
struct Asked {
    source: String,
    to: String,
    apply: bool,
    force: bool,
    json: bool,
}

fn parse(args: &[String]) -> Option<Asked> {
    let mut positional = Vec::new();
    let (mut to, mut apply, mut force, mut json) = (None, false, false, false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--to" => to = Some(args.next()?.clone()),
            "--apply" => apply = true,
            "--force" => force = true,
            "--json" => json = true,
            flag if flag.starts_with("--") => return None,
            _ => positional.push(arg.clone()),
        }
    }
    let [source] = positional.as_slice() else {
        return None;
    };
    let to = to?;
    (apply || !force).then(|| Asked {
        source: source.clone(),
        to,
        apply,
        force,
        json,
    })
}

/// `path` without `.`, `..` and a leading `./`, or `None` when it climbs above the root.
pub fn normal(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

fn join(dir: &str, path: &str) -> String {
    match dir {
        "" | "." => path.to_string(),
        dir => format!("{dir}/{path}"),
    }
}

/// `name` without its last extension.
fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// The files a move takes, each with where it lands: `files` are those of the project.
pub fn moves(
    files: &BTreeSet<String>,
    source: &str,
    to: &str,
) -> Result<BTreeMap<String, String>, String> {
    let above = || format!("`{to}` is above the root of the project");
    let source = normal(source).ok_or_else(|| format!("`{source}` is above the root"))?;
    let mut moves = BTreeMap::new();
    if files.contains(&source) {
        let destination = normal(to).ok_or_else(above)?;
        // A spec beside the file goes with it, renamed as it is.
        let (old, new) = (stem(name(&source)), stem(name(&destination)));
        for sibling in files.iter().filter(|f| parent(f) == parent(&source)) {
            let rest = name(sibling)
                .strip_prefix(old)
                .and_then(|r| r.strip_prefix('.'));
            if let Some(rest) = rest.filter(|r| r.contains("spec.") || r.contains("test.")) {
                moves.insert(
                    sibling.clone(),
                    join(parent(&destination), &format!("{new}.{rest}")),
                );
            }
        }
        moves.insert(source, destination);
        return Ok(moves);
    }
    let glob = conventions::config::matcher(&source)?;
    let dirs: BTreeSet<&str> = (files.iter())
        .flat_map(|file| {
            let mut dirs = Vec::new();
            let mut dir = parent(file);
            while !dir.is_empty() {
                dirs.push(dir);
                dir = parent(dir);
            }
            dirs
        })
        .filter(|dir| *dir == source || glob.is_match(dir))
        .collect();
    if dirs.is_empty() {
        return Err(format!("`{source}` matches no file or folder"));
    }
    for dir in &dirs {
        let destination = match to.starts_with('.') {
            true => normal(&join(dir, to)),
            false => normal(to),
        }
        .ok_or_else(above)?;
        let prefix = format!("{dir}/");
        for file in files.iter().filter(|f| f.starts_with(&prefix)) {
            let new = join(&destination, &file[prefix.len()..]);
            if let Some(other) = moves.insert(file.clone(), new.clone())
                && other != new
            {
                return Err(format!("`{file}` is under two folders that move apart"));
            }
        }
    }
    Ok(moves)
}

/// The ids of the rules that apply to `file`.
fn applying(rules: &Rules, file: &str) -> BTreeSet<String> {
    crate::describe::applying(rules, file)
        .into_iter()
        .map(|(about, _)| about.id.to_string())
        .collect()
}

/// The specifier that names `new` from the folder `from`, written the way `written` named `old`:
/// with its extension or without, or as the folder of an index.
fn rewritten(written: &str, old: &str, new: &str, from: &str) -> Result<String, String> {
    let last = name(written);
    let new_form = if last == name(old) {
        new.to_string()
    } else if stem(name(old)) == "index" && last != "index" && !last.contains('.') {
        // `./x` named `x/index.ts`: still a folder if the file is still an index.
        match stem(name(new)) {
            "index" => parent(new).to_string(),
            _ => join(parent(new), stem(name(new))),
        }
    } else if last.contains('.') && stem(last) == stem(name(old)) {
        // `./x.js` for `x.ts`, as TypeScript writes it: the written extension stays.
        let extension = last.rsplit_once('.').map_or("", |(_, e)| e);
        join(parent(new), &format!("{}.{extension}", stem(name(new))))
    } else {
        join(parent(new), stem(name(new)))
    };
    if written.starts_with('.') {
        return Ok(relative(from, &new_form));
    }
    // A package name or an alias: its tail names the file, from a base the move keeps.
    let old_form = written_form(written, old);
    let segments: Vec<&str> = written.split('/').collect();
    let old_segments: Vec<&str> = old_form.split('/').collect();
    let tail = (segments.iter().rev())
        .zip(old_segments.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let base = &old_segments[..old_segments.len() - tail];
    let new_segments: Vec<&str> = new_form.split('/').collect();
    let kept = tail > 0 && tail < segments.len() && new_segments.starts_with(base);
    match kept {
        true => {
            let mut specifier = segments[..segments.len() - tail].to_vec();
            specifier.extend(&new_segments[base.len()..]);
            Ok(specifier.join("/"))
        }
        false => Err(format!("cannot rewrite `{written}`")),
    }
}

/// The path of `old` as `written` names it: without the extension it leaves out, or as the
/// folder of an index.
fn written_form(written: &str, old: &str) -> String {
    let last = name(written);
    if last == name(old) {
        old.to_string()
    } else if stem(name(old)) == "index" && last != "index" {
        parent(old).to_string()
    } else {
        join(parent(old), stem(name(old)))
    }
}

/// The relative specifier from the folder `from` to `to`.
fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').filter(|p| !p.is_empty()).collect();
    let to_parts: Vec<&str> = to.split('/').filter(|p| !p.is_empty()).collect();
    let common = (from.iter().zip(&to_parts))
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts = vec![".."; from.len() - common];
    parts.extend(&to_parts[common..]);
    let path = parts.join("/");
    match path.starts_with("..") {
        true => path,
        false => format!("./{path}"),
    }
}

/// An import to rewrite: the file it is in (as it is now), its line, and its specifier, before
/// and after.
#[derive(Debug, PartialEq, Eq)]
struct Rewrite {
    file: String,
    line: u32,
    from: String,
    to: String,
}

/// The imports to rewrite for `moves`, in the files of `graph` under `root`.
fn rewrites(
    root: &Path,
    graph: &Graph,
    moves: &BTreeMap<String, String>,
) -> Result<Vec<Rewrite>, String> {
    let root = sugomi_core::resolve::canonical(root);
    let walked = sugomi_core::walk::files(&root);
    let resolver =
        Resolver::default().with_workspaces(sugomi_core::workspaces::packages(&root, &walked));
    let after = |file: &str| moves.get(file).cloned().unwrap_or_else(|| file.to_string());
    let mut rewrites = Vec::new();
    for (file, module) in &graph.modules {
        let touched =
            moves.contains_key(file) || module.imports.keys().any(|t| moves.contains_key(t));
        if !touched {
            continue;
        }
        let path = root.join(file);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let imports = sugomi_core::parse::parse(&text, &path, |_, semantic| {
            sugomi_core::imports::imports(semantic)
        })
        .unwrap_or_default();
        for import in imports {
            // A package, a builtin or a file outside the project does not move.
            let target = match resolver.resolve(&path, &import.specifier) {
                Target::File(target) => target.strip_prefix(&root).ok().map(Path::to_path_buf),
                _ => None,
            };
            let Some(target) = target else {
                continue;
            };
            let target = target.to_string_lossy().replace('\\', "/");
            let moved = moves.contains_key(&target);
            // An import by name of a file that stays names it still.
            if !moved && !import.specifier.starts_with('.') {
                continue;
            }
            let specifier = rewritten(
                &import.specifier,
                &target,
                &after(&target),
                parent(&after(file)),
            )
            .map_err(|why| format!("{why} in {file}:{}", import.line))?;
            if specifier != import.specifier {
                rewrites.push(Rewrite {
                    file: file.clone(),
                    line: import.line,
                    from: import.specifier,
                    to: specifier,
                });
            }
        }
    }
    Ok(rewrites)
}

/// An import that the move would newly put across a boundary: the importer and the imported
/// file (as they are now), and the rule.
struct Crossing {
    file: String,
    target: String,
    rule: String,
}

/// What a move would change.
struct Impact {
    moves: BTreeMap<String, String>,
    start: BTreeSet<String>,
    stop: BTreeSet<String>,
    importers: BTreeSet<String>,
    crossings: Vec<Crossing>,
    rewrites: Result<Vec<Rewrite>, String>,
    opaque: Vec<String>,
}

fn impact(root: &Path, rules: &Rules, source: &str, to: &str) -> Result<Impact, String> {
    let files: BTreeSet<String> = sugomi_core::walk::files(root)
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect();
    let moves = moves(&files, source, to)?;
    let mut landing = BTreeMap::new();
    for (old, new) in &moves {
        if let Some(other) = landing.insert(new, old) {
            return Err(format!("{other} and {old} would both land on {new}"));
        }
        if files.contains(new) && !moves.contains_key(new) {
            return Err(format!("{new} exists already"));
        }
    }
    let graph = Graph::load(root);
    let (mut before, mut after) = (BTreeSet::new(), BTreeSet::new());
    for (old, new) in &moves {
        before.extend(applying(rules, old));
        after.extend(applying(rules, new));
    }
    let after_of = |file: &str| moves.get(file).cloned().unwrap_or_else(|| file.to_string());
    let mut importers = BTreeSet::new();
    let mut crossings = Vec::new();
    for (file, module) in &graph.modules {
        for target in module.imports.keys() {
            if !moves.contains_key(file) && !moves.contains_key(target) {
                continue;
            }
            if !moves.contains_key(file) {
                importers.insert(file.clone());
            }
            let Some(layers) = &rules.layers else {
                continue;
            };
            let now = layers::check::verdict(layers, file, target).map(|(rule, _)| rule);
            let then = layers::check::verdict(layers, &after_of(file), &after_of(target));
            if let Some((rule, _)) = then.filter(|(rule, _)| now.as_ref() != Some(rule)) {
                crossings.push(Crossing {
                    file: file.clone(),
                    target: target.clone(),
                    rule,
                });
            }
        }
    }
    let opaque = (graph.modules.iter())
        .filter(|(_, module)| module.opaque)
        .map(|(file, _)| file.clone())
        .collect();
    Ok(Impact {
        rewrites: rewrites(root, &graph, &moves),
        start: after.difference(&before).cloned().collect(),
        stop: before.difference(&after).cloned().collect(),
        moves,
        importers,
        crossings,
        opaque,
    })
}

fn human(impact: &Impact, out: &mut dyn Write) {
    match impact.moves.len() {
        1 => {
            let (old, new) = impact.moves.iter().next().expect("one move");
            let _ = writeln!(out, "Moving `{old}` to `{new}`:");
        }
        n => {
            let _ = writeln!(out, "Moving {n} files:");
            for (old, new) in &impact.moves {
                let _ = writeln!(out, "  {old} → {new}");
            }
        }
    }
    let list = |set: &BTreeSet<String>| set.iter().cloned().collect::<Vec<_>>().join(", ");
    if !impact.start.is_empty() {
        let _ = writeln!(
            out,
            "\n  Rules that would start applying: {}",
            list(&impact.start)
        );
    }
    if !impact.stop.is_empty() {
        let _ = writeln!(
            out,
            "\n  Rules that would stop applying: {}",
            list(&impact.stop)
        );
    }
    let crossing = impact.crossings.len();
    let _ = match impact.importers.len() {
        0 => writeln!(out, "\n  No file imports it."),
        1 => writeln!(
            out,
            "\n  1 file imports it, {crossing} imports would newly cross a boundary"
        ),
        n => writeln!(
            out,
            "\n  {n} files import it, {crossing} imports would newly cross a boundary"
        ),
    };
    for c in &impact.crossings {
        let _ = writeln!(out, "    {} → {} — {}", c.file, c.target, c.rule);
    }
    let _ = match &impact.rewrites {
        Ok(rewrites) => {
            let files: BTreeSet<&str> = rewrites.iter().map(|r| r.file.as_str()).collect();
            writeln!(
                out,
                "\n  {} imports would be rewritten, in {} files.",
                rewrites.len(),
                files.len()
            )
        }
        Err(why) => writeln!(out, "\n  The imports cannot all be rewritten: {why}."),
    };
    if !impact.opaque.is_empty() {
        let _ = writeln!(
            out,
            "\n  {} files import a module named only at runtime, which may be one of these. Check \
             them by hand:",
            impact.opaque.len()
        );
        for file in &impact.opaque {
            let _ = writeln!(out, "    {file}");
        }
    }
}

fn as_json(impact: &Impact) -> serde_json::Value {
    let moves: Vec<_> = (impact.moves.iter())
        .map(|(from, to)| json!({ "from": from, "to": to }))
        .collect();
    let crossings: Vec<_> = (impact.crossings.iter())
        .map(|c| json!({ "file": c.file, "imports": c.target, "rule": c.rule }))
        .collect();
    let (rewrites, unrewritable) = match &impact.rewrites {
        Ok(rewrites) => {
            let list: Vec<_> = (rewrites.iter())
                .map(|r| json!({ "file": r.file, "line": r.line, "from": r.from, "to": r.to }))
                .collect();
            (json!(list), json!(null))
        }
        Err(why) => (json!([]), json!(why)),
    };
    json!({
        "moves": moves,
        "start": impact.start,
        "stop": impact.stop,
        "importers": impact.importers,
        "newlyCrossing": crossings,
        "rewrites": rewrites,
        "unrewritable": unrewritable,
        "opaque": impact.opaque,
    })
}

/// Carries `impact` out in `root`: git mv, rewrite the imports, remove the folders it empties.
fn apply(root: &Path, impact: &Impact, force: bool) -> Result<String, String> {
    let rewrites = impact
        .rewrites
        .as_ref()
        .map_err(|why| format!("{why}, so nothing moved"))?;
    if !impact.opaque.is_empty() && !force {
        return Err(format!(
            "{} files import a module named only at runtime, which may be one of these: {}. \
             Check them, then run again with --force",
            impact.opaque.len(),
            impact.opaque.join(", ")
        ));
    }
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
    };
    match git(&["status", "--porcelain"]) {
        None => return Err("--apply moves files with git, and this is no git repository".into()),
        Some(status) if !status.trim().is_empty() => {
            return Err(
                "the working tree has changes: commit or stash them, so the move is a diff of \
                 its own"
                    .into(),
            );
        }
        Some(_) => {}
    }
    // Every text is rewritten before a file moves: a refusal changes nothing.
    let mut texts: BTreeMap<&str, String> = BTreeMap::new();
    for rewrite in rewrites {
        let text = (texts.remove(rewrite.file.as_str())).unwrap_or_else(|| {
            std::fs::read_to_string(root.join(&rewrite.file)).unwrap_or_default()
        });
        // The specifier is on the line of its import, or below it when the import spans lines.
        let start: usize = (text.split('\n').take(rewrite.line as usize - 1))
            .map(|line| line.len() + 1)
            .sum();
        let found = ['\'', '"', '`']
            .into_iter()
            .filter_map(|quote| {
                let quoted = format!("{quote}{}{quote}", rewrite.from);
                let at = text[start..].find(&quoted)?;
                Some((start + at, quoted.len(), quote))
            })
            .min();
        let Some((at, length, quote)) = found else {
            return Err(format!(
                "cannot find `{}` as written in {}:{}, so nothing moved",
                rewrite.from, rewrite.file, rewrite.line
            ));
        };
        let replaced = format!("{quote}{}{quote}", rewrite.to);
        let text = format!("{}{replaced}{}", &text[..at], &text[at + length..]);
        texts.insert(&rewrite.file, text);
    }
    for (old, new) in &impact.moves {
        let parent_dir = root.join(new);
        // A folder that cannot be made is git mv's to report.
        let _ = std::fs::create_dir_all(parent_dir.parent().expect("a file is in a folder"));
        git(&["mv", old, new]).ok_or(format!("git mv {old} {new} failed"))?;
    }
    for (file, text) in &texts {
        let at = impact.moves.get(*file).map_or(*file, String::as_str);
        (std::fs::write(root.join(at), text).ok()).ok_or(format!("cannot write {at}"))?;
    }
    let mut emptied = 0;
    for old in impact.moves.keys() {
        let mut dir = parent(old);
        while !dir.is_empty() && std::fs::remove_dir(root.join(dir)).is_ok() {
            emptied += 1;
            dir = parent(dir);
        }
    }
    let files: BTreeSet<&str> = rewrites.iter().map(|r| r.file.as_str()).collect();
    Ok(format!(
        "Moved {} files, rewrote {} imports in {} files and removed {emptied} emptied folders.",
        impact.moves.len(),
        rewrites.len(),
        files.len()
    ))
}

/// Runs `sugomi impact <args>` in `root`; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if args == ["--help"] {
        let _ = writeln!(out, "{HELP}\n\n{USAGE}");
        return 0;
    }
    let Some(asked) = parse(args) else {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    };
    let done = Rules::load(root).and_then(|rules| {
        let impact = impact(root, &rules, &asked.source, &asked.to)?;
        match (asked.apply, asked.json) {
            (false, true) => {
                let _ = writeln!(out, "{}", as_json(&impact));
            }
            (false, false) => human(&impact, out),
            (true, _) => {
                let done = apply(root, &impact, asked.force)?;
                let _ = writeln!(out, "{done}");
            }
        }
        Ok(())
    });
    match done {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_specifier_is_rewritten_the_way_it_was_written() {
        let cases = [
            ("./b", "src/a/b.ts", "src/c/b.ts", "src/a", "../c/b"),
            ("./b.ts", "src/a/b.ts", "src/c/d.ts", "src/a", "../c/d.ts"),
            ("./b.js", "src/a/b.ts", "src/c/d.ts", "src/a", "../c/d.js"),
            ("./b", "src/a/b/index.ts", "src/c/index.ts", "src/a", "../c"),
            (
                "./b",
                "src/a/b/index.ts",
                "src/c/main.ts",
                "src/a",
                "../c/main",
            ),
            ("../x/y", "x/y.ts", "x/z/y.ts", "src", "../x/z/y"),
            ("./y", "y.ts", "w/y.ts", "", "./w/y"),
            (
                "@org/domain/email/x",
                "pkgs/domain/src/email/x.ts",
                "pkgs/domain/src/id/x.ts",
                "a",
                "@org/domain/id/x",
            ),
            (
                "@Http/connection",
                "api/Http/connection.ts",
                "api/Http/net/connection.ts",
                "a",
                "@Http/net/connection",
            ),
            ("@lib/x.ts", "lib/x.ts", "lib/y/x.ts", "a", "@lib/y/x.ts"),
        ];
        for (written, old, new, from, expected) in cases {
            assert_eq!(
                rewritten(written, old, new, from).as_deref(),
                Ok(expected),
                "{written}"
            );
        }
        assert_eq!(
            rewritten(
                "@org/domain",
                "pkgs/domain/src/index.ts",
                "pkgs/other/index.ts",
                "a"
            ),
            Err("cannot rewrite `@org/domain`".into())
        );
        assert_eq!(
            rewritten(
                "@Http/connection",
                "api/Http/connection.ts",
                "web/connection.ts",
                "a"
            ),
            Err("cannot rewrite `@Http/connection`".into())
        );
    }

    #[test]
    fn paths_are_normal_and_relative() {
        assert_eq!(normal("./a/../b//c/."), Some("b/c".into()));
        assert_eq!(normal("../a"), None);
        assert_eq!(relative("a/b", "a/c/d"), "../c/d");
        assert_eq!(relative("", "a"), "./a");
        assert_eq!(relative("a", "a/b"), "./b");
        assert_eq!(join(".", "x"), "x");
    }

    #[test]
    fn a_move_takes_a_file_with_its_spec_or_the_files_of_folders() {
        let files: BTreeSet<String> = [
            "src/a/shared/is-id.ts",
            "src/a/shared/is-id.spec.ts",
            "src/a/shared/is-id.unit.test.ts",
            "src/a/shared/is-identity.ts",
            "src/a/shared/deep/x.ts",
            "src/b/shared/y.ts",
        ]
        .map(str::to_string)
        .into();
        let moved = |source: &str, to: &str| moves(&files, source, to);
        assert_eq!(
            moved("src/a/shared/is-id.ts", "src/a/calcs/is-valid.ts").unwrap(),
            BTreeMap::from([
                (
                    "src/a/shared/is-id.spec.ts".into(),
                    "src/a/calcs/is-valid.spec.ts".into()
                ),
                (
                    "src/a/shared/is-id.ts".into(),
                    "src/a/calcs/is-valid.ts".into()
                ),
                (
                    "src/a/shared/is-id.unit.test.ts".into(),
                    "src/a/calcs/is-valid.unit.test.ts".into()
                ),
            ])
        );
        let batch = moved("src/*/shared", "../calcs").unwrap();
        assert_eq!(batch["src/a/shared/deep/x.ts"], "src/a/calcs/deep/x.ts");
        assert_eq!(batch["src/b/shared/y.ts"], "src/b/calcs/y.ts");
        assert_eq!(batch.len(), 6);
        assert_eq!(
            moved("src/b/shared", "lib").unwrap()["src/b/shared/y.ts"],
            "lib/y.ts"
        );
        assert_eq!(
            moved("src/**", "../x").unwrap_err(),
            "`src/a/shared/deep/x.ts` is under two folders that move apart"
        );
        assert_eq!(
            moved("nothing", "x").unwrap_err(),
            "`nothing` matches no file or folder"
        );
        assert_eq!(moved("../x", "x").unwrap_err(), "`../x` is above the root");
        assert_eq!(
            moved("src/b/shared/y.ts", "../y.ts").unwrap_err(),
            "`../y.ts` is above the root of the project"
        );
        assert_eq!(moved("src/[", "x").unwrap_err(), "invalid glob `src/[`");
    }
}

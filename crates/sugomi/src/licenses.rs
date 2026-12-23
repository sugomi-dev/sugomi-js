//! `sugomi licenses`: the licenses of the dependencies that the `licenses` section of
//! `sugomi.json` forbids, or does not allow.

use std::io::Write;
use std::path::Path;

use globset::{GlobBuilder, GlobMatcher};
use schemars::JsonSchema;
use serde::Deserialize;
use sugomi_core::config::{Error, section};
use sugomi_core::findings::{FLAGS, Finding, Level, Report};

/// The configuration of `sugomi licenses`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(rename = "Licenses")]
pub struct Config {
    /// Licenses no dependency may have, as SPDX ids or globs of them: `GPL-*`. Case is ignored.
    #[serde(default)]
    pub forbid: Vec<String>,
    /// When given, the only licenses a dependency may have; a dependency that declares none
    /// breaks it too.
    #[serde(default)]
    pub allow: Option<Vec<String>>,
    /// Dependencies left out, by name or glob of names: `@acme/*`.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Whether the devDependencies are checked too, and not only the dependencies.
    #[serde(default)]
    pub include_dev: bool,
}

/// The ids the findings report under.
const FORBID: &str = "licenses-forbid";
const ALLOW: &str = "licenses-allow";
const NOT_INSTALLED: &str = "licenses-not-installed";

pub fn usage() -> String {
    format!(
        "usage: sugomi licenses {FLAGS} | sugomi licenses --list [--json] | sugomi licenses --help"
    )
}

const HELP: &str = r#"sugomi licenses reads the license of each dependency of package.json, from its
package.json in node_modules (in the project's or in a folder above it, as Node finds it), and
finds the ones the "licenses" section of sugomi.json forbids or does not allow:

  "licenses": {
    "forbid": ["GPL-*", "AGPL-*"],
    "allow": ["MIT", "ISC", "Apache-2.0", "BSD-*"],
    "ignore": ["@acme/*"],
    "includeDev": false
  }

  forbid      licenses no dependency may have: SPDX ids, or globs of them, case ignored
  allow       when given, the only licenses a dependency may have; no license breaks it too
  ignore      dependencies left out, by name or glob of names
  includeDev  check the devDependencies too

A license is an SPDX expression: a dependency licensed `MIT OR GPL-3.0-only` passes when one of
the two does, one licensed `MIT AND GPL-3.0-only` when both do; `WITH` an exception counts as
the license it qualifies. A dependency that is not installed is a warning.

  --list            print every dependency with its license, and check nothing
  --json            print the findings (or the list) as JSON
  --github          print GitHub Actions annotations
  --summary         print the count of findings by rule
  --level <level>   show only the errors, or only the warnings

0 without errors, 1 with them, 2 on an error of the command."#;

/// A dependency, as installed: its version and license, `None` when it is not installed.
struct Dependency {
    name: String,
    /// The folder, from the root, of the package that declares it: empty for the root.
    dir: String,
    installed: Option<(String, Option<String>)>,
}

/// What `sugomi licenses` is asked: the list of the licenses, or the check of them.
enum Mode {
    List { json: bool },
    Check(Report),
}

/// Runs `sugomi licenses <args>` in `root` and returns its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if let [arg] = args
        && arg == "--help"
    {
        let _ = writeln!(out, "{HELP}\n\n{}", usage());
        return 0;
    }
    let mode = match args {
        [list] if list == "--list" => Some(Mode::List { json: false }),
        [list, json] if list == "--list" && json == "--json" => Some(Mode::List { json: true }),
        _ => Report::parse(args).map(Mode::Check),
    };
    let Some(mode) = mode else {
        let _ = writeln!(err, "{}", usage());
        return 2;
    };
    let done = load(root).and_then(|config| {
        let dependencies = dependencies(root, config.include_dev)?;
        match mode {
            Mode::List { json } => Ok(inventory(&dependencies, json, out)),
            Mode::Check(report) => report.print(root, &check(&config, &dependencies)?, out),
        }
    });
    done.unwrap_or_else(|error| {
        let _ = writeln!(err, "error: {error}");
        2
    })
}

/// The `licenses` section of the `sugomi.json` at `root`; the default without the file or the
/// section.
pub fn load(root: &Path) -> Result<Config, String> {
    match section(root, "licenses") {
        Ok(value) => {
            serde_json::from_value(value).map_err(|e| format!("invalid sugomi.json: licenses: {e}"))
        }
        Err(Error::Missing(_) | Error::NoSection(_)) => Ok(Config::default()),
        Err(error) => Err(error.to_string()),
    }
}

/// The dependencies of the package.json at `root` and of its workspaces, by name, and where
/// Node finds each from the package that declares it. A package two of them find alike is one.
fn dependencies(root: &Path, include_dev: bool) -> Result<Vec<Dependency>, String> {
    let walked = sugomi_core::walk::files(root);
    let dirs =
        std::iter::once(String::new()).chain(sugomi_core::workspaces::discover(root, &walked));
    let mut found: Vec<Dependency> = Vec::new();
    for dir in dirs {
        let path = root.join(&dir).join("package.json");
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| {
            let name = format!("{dir}/package.json");
            format!("invalid {}: {e}", name.trim_start_matches('/'))
        })?;
        let mut sections = vec!["dependencies"];
        if include_dev {
            sections.push("devDependencies");
        }
        let names = (sections.iter())
            .filter_map(|section| json[section].as_object())
            .flat_map(|deps| deps.keys().cloned());
        for name in names {
            let installed = installed(&root.join(&dir), &name);
            if !found
                .iter()
                .any(|d| d.name == name && d.installed == installed)
            {
                found.push(Dependency {
                    name,
                    dir: dir.clone(),
                    installed,
                });
            }
        }
    }
    found.sort_by(|a, b| (&a.name, &a.installed).cmp(&(&b.name, &b.installed)));
    Ok(found)
}

/// The version and license of the package `name` that Node would load from `root`: in the
/// node_modules of `root` or of a folder above it.
fn installed(root: &Path, name: &str) -> Option<(String, Option<String>)> {
    let found = root.ancestors().find_map(|dir| {
        let text =
            std::fs::read_to_string(dir.join("node_modules").join(name).join("package.json"));
        text.ok()
    })?;
    let json: serde_json::Value = serde_json::from_str(&found).ok()?;
    let version = json["version"].as_str().unwrap_or("?").to_string();
    Some((version, license(&json)))
}

/// The license a package.json declares: `license` as SPDX, or the `{ "type" }` of old, or the
/// `licenses` list of old, any of them.
fn license(json: &serde_json::Value) -> Option<String> {
    let kind = |value: &serde_json::Value| {
        (value.as_str())
            .or_else(|| value["type"].as_str())
            .map(str::to_string)
    };
    kind(&json["license"]).or_else(|| {
        let types: Vec<String> = json["licenses"]
            .as_array()?
            .iter()
            .filter_map(kind)
            .collect();
        (!types.is_empty()).then(|| types.join(" OR "))
    })
}

/// `--list`: every dependency with its license.
fn inventory(dependencies: &[Dependency], json: bool, out: &mut dyn Write) -> u8 {
    if json {
        let list: Vec<serde_json::Value> = (dependencies.iter())
            .map(|d| {
                let (version, license) = d.installed.clone().unzip();
                serde_json::json!({ "name": d.name, "version": version, "license": license.flatten() })
            })
            .collect();
        let _ = writeln!(out, "{}", serde_json::json!({ "dependencies": list }));
        return 0;
    }
    let rows: Vec<(String, &str)> = (dependencies.iter())
        .map(|d| match &d.installed {
            Some((version, license)) => (
                format!("{}@{version}", d.name),
                license.as_deref().unwrap_or("none"),
            ),
            None => (d.name.clone(), "not installed"),
        })
        .collect();
    let width = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    for (name, license) in rows {
        let _ = writeln!(out, "{name:width$}  {license}");
    }
    0
}

fn globs(patterns: &[String]) -> Result<Vec<GlobMatcher>, String> {
    (patterns.iter())
        .map(|pattern| {
            let glob = GlobBuilder::new(pattern).case_insensitive(true).build();
            glob.map(|glob| glob.compile_matcher())
                .map_err(|_| format!("invalid sugomi.json: licenses: invalid glob `{pattern}`"))
        })
        .collect()
}

/// The findings of the dependencies against `config`.
fn check(config: &Config, dependencies: &[Dependency]) -> Result<Vec<Finding>, String> {
    let forbid = globs(&config.forbid)?;
    let allow = config.allow.as_deref().map(globs).transpose()?;
    let ignore = globs(&config.ignore)?;
    let mut findings = Vec::new();
    for dependency in dependencies {
        let name = &dependency.name;
        if ignore.iter().any(|glob| glob.is_match(name)) {
            continue;
        }
        let finding = |rule: &str, level: Level, message: String| Finding {
            rule: rule.into(),
            level,
            file: match dependency.dir.as_str() {
                "" => format!("node_modules/{name}"),
                dir => format!("{dir}/node_modules/{name}"),
            },
            line: None,
            message,
            why: None,
            decision: None,
            import: None,
        };
        let Some((version, license)) = &dependency.installed else {
            let message =
                format!("{name} is not installed: install the dependencies to check its license");
            findings.push(finding(NOT_INSTALLED, Level::Warn, message));
            continue;
        };
        let Some(license) = license else {
            if allow.is_some() {
                let message = format!(
                    "{name}@{version} declares no license, and licenses.allow names the ones a \
                     dependency may have"
                );
                findings.push(finding(ALLOW, Level::Error, message));
            }
            continue;
        };
        let expression = parse(license);
        let forbidden = |id: &str| forbid.iter().any(|glob| glob.is_match(id));
        let allowed = |id: &str| {
            allow
                .as_ref()
                .is_none_or(|a| a.iter().any(|g| g.is_match(id)))
        };
        let rule = if !expression.passes(&|id| !forbidden(id)) {
            (FORBID, "licenses.forbid refuses")
        } else if !expression.passes(&|id| allowed(id)) {
            (ALLOW, "licenses.allow leaves out")
        } else {
            continue;
        };
        let message = format!("{name}@{version} is licensed {license}, which {}", rule.1);
        findings.push(finding(rule.0, Level::Error, message));
    }
    Ok(findings)
}

/// An SPDX license expression.
#[derive(Debug, PartialEq)]
enum Expression {
    Id(String),
    Or(Vec<Expression>),
    And(Vec<Expression>),
}

impl Expression {
    /// Whether the expression passes when its licenses pass `id`: one alternative of an OR,
    /// every part of an AND.
    fn passes(&self, id: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Self::Id(license) => id(license),
            Self::Or(alternatives) => alternatives.iter().any(|e| e.passes(id)),
            Self::And(parts) => parts.iter().all(|e| e.passes(id)),
        }
    }
}

/// The expression `text`; one that does not parse is one license, named as written.
fn parse(text: &str) -> Expression {
    let spaced = text.replace('(', " ( ").replace(')', " ) ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut at = 0;
    match or(&tokens, &mut at) {
        Some(expression) if at == tokens.len() => expression,
        _ => Expression::Id(text.to_string()),
    }
}

fn or(tokens: &[&str], at: &mut usize) -> Option<Expression> {
    let mut alternatives = vec![and(tokens, at)?];
    while tokens
        .get(*at)
        .is_some_and(|t| t.eq_ignore_ascii_case("OR"))
    {
        *at += 1;
        alternatives.push(and(tokens, at)?);
    }
    Some(match alternatives.len() {
        1 => alternatives.remove(0),
        _ => Expression::Or(alternatives),
    })
}

fn and(tokens: &[&str], at: &mut usize) -> Option<Expression> {
    let mut parts = vec![term(tokens, at)?];
    while tokens
        .get(*at)
        .is_some_and(|t| t.eq_ignore_ascii_case("AND"))
    {
        *at += 1;
        parts.push(term(tokens, at)?);
    }
    Some(match parts.len() {
        1 => parts.remove(0),
        _ => Expression::And(parts),
    })
}

/// A license, `WITH` an exception or not, or an expression in parentheses.
fn term(tokens: &[&str], at: &mut usize) -> Option<Expression> {
    let token = *tokens.get(*at)?;
    *at += 1;
    if token == "(" {
        let inner = or(tokens, at)?;
        (tokens.get(*at) == Some(&")")).then(|| *at += 1)?;
        return Some(inner);
    }
    let keyword = ["OR", "AND", "WITH", ")"]
        .iter()
        .any(|k| token.eq_ignore_ascii_case(k));
    if keyword {
        return None;
    }
    // The exception narrows what the license asks; the license is still the one to judge.
    if tokens
        .get(*at)
        .is_some_and(|t| t.eq_ignore_ascii_case("WITH"))
    {
        tokens.get(*at + 1)?;
        *at += 2;
    }
    Some(Expression::Id(token.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> Expression {
        Expression::Id(text.into())
    }

    #[test]
    fn an_expression_is_ors_of_ands_of_licenses() {
        assert_eq!(parse("MIT"), id("MIT"));
        assert_eq!(
            parse("MIT or (ISC AND BSD-2-Clause) OR Apache-2.0 WITH LLVM-exception"),
            Expression::Or(vec![
                id("MIT"),
                Expression::And(vec![id("ISC"), id("BSD-2-Clause")]),
                id("Apache-2.0"),
            ])
        );
    }

    #[test]
    fn an_expression_that_does_not_parse_is_one_license_as_written() {
        for text in [
            "MIT OR",
            "MIT AND",
            "(",
            "(MIT",
            "(MIT ISC)",
            "MIT WITH",
            "AND",
            ")",
            "MIT ISC",
            "",
        ] {
            assert_eq!(parse(text), id(text), "{text}");
        }
    }
}

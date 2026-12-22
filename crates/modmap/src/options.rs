//! What one diagram shows, written as flags: in its marker (`<!-- sugomi:map:start src --depth 2 -->`)
//! or on the command line.

/// What one diagram shows.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Options {
    /// The folder drawn, relative to where the diagram is: empty for that folder.
    pub path: String,
    /// One node per folder this many levels down; `None` picks the level that keeps the
    /// diagram readable.
    pub depth: Option<usize>,
    /// One node per file, however many there are.
    pub files: bool,
    /// Only the files that match one of these globs, relative to `path`.
    pub include: Vec<String>,
    /// Not the files that match one of these globs.
    pub exclude: Vec<String>,
    /// The packages each module imports, as nodes.
    pub packages: bool,
    /// The tests too, left out by default: they import everything and hide the design.
    pub tests: bool,
    /// Only these files or folders, relative to `path`, and the files they import or are
    /// imported by.
    pub focus: Vec<String>,
    /// Only the files from which these files or folders are reached through imports, and them.
    pub reaches: Vec<String>,
    /// The language the diagram is written in.
    pub format: Format,
}

/// The language a diagram is written in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// A Mermaid flowchart, which GitHub renders in Markdown.
    #[default]
    Mermaid,
    /// A Graphviz digraph, for `dot -Tsvg`.
    Dot,
    /// One HTML page to explore the graph in a browser.
    Html,
}

impl Options {
    /// The options written as flags, in a marker or on the command line: a folder, `--depth
    /// <n>`, `--include <glob>`, `--exclude <glob>`, `--files`, `--packages`, `--tests`,
    /// `--focus <path>`, `--reaches <path>` and `--format <mermaid|dot>`. Fails with what is
    /// wrong.
    pub fn from_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
            match arg {
                "--depth" => {
                    let value = value()?;
                    let depth = value.parse().ok().filter(|depth| *depth > 0);
                    options.depth = Some(depth.ok_or_else(|| {
                        format!("--depth must be a whole number from 1: {value}")
                    })?);
                }
                "--include" | "--exclude" => {
                    let glob = value()?;
                    globset::Glob::new(glob)
                        .map_err(|error| format!("{arg} {glob} is no glob: {}", error.kind()))?;
                    match arg {
                        "--include" => options.include.push(glob.to_string()),
                        _ => options.exclude.push(glob.to_string()),
                    }
                }
                "--focus" | "--reaches" => {
                    let path = value()?;
                    let path = path.strip_prefix("./").unwrap_or(path);
                    let path = path.strip_suffix('/').unwrap_or(path).to_string();
                    match arg {
                        "--focus" => options.focus.push(path),
                        _ => options.reaches.push(path),
                    }
                }
                "--format" => {
                    options.format = match value()? {
                        "mermaid" => Format::Mermaid,
                        "dot" => Format::Dot,
                        "html" => Format::Html,
                        other => {
                            return Err(format!("--format must be mermaid, dot or html: {other}"));
                        }
                    }
                }
                "--files" => options.files = true,
                "--packages" => options.packages = true,
                "--tests" => options.tests = true,
                flag if flag.starts_with("--") => {
                    return Err(format!(
                        "unknown option {flag}: sugomi map knows --depth, --include, --exclude, \
                         --files, --packages, --tests, --focus, --reaches and --format"
                    ));
                }
                folder if options.path.is_empty() => options.path = folder.to_string(),
                folder => {
                    return Err(format!(
                        "two folders to draw: {} and {folder}",
                        options.path
                    ));
                }
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Result<Options, String> {
        Options::from_args(text.split_whitespace())
    }

    #[test]
    fn no_flags_draw_the_folder_of_the_diagram() {
        assert_eq!(args(""), Ok(Options::default()));
    }

    #[test]
    fn every_option_as_flags() {
        assert_eq!(
            args(
                "src/api --depth 2 --include **/*.ts --include *.js --exclude gen/** --files \
                 --packages --tests --focus lib/ --focus ./a.js --reaches db --format dot"
            ),
            Ok(Options {
                path: "src/api".into(),
                depth: Some(2),
                files: true,
                include: vec!["**/*.ts".into(), "*.js".into()],
                exclude: vec!["gen/**".into()],
                packages: true,
                tests: true,
                focus: vec!["lib".into(), "a.js".into()],
                reaches: vec!["db".into()],
                format: Format::Dot,
            })
        );
    }

    #[test]
    fn mermaid_is_the_format_by_default() {
        assert_eq!(args("--format mermaid").unwrap().format, Format::Mermaid);
        assert_eq!(args("").unwrap().format, Format::Mermaid);
    }

    #[test]
    fn a_folder_can_have_the_name_of_an_option() {
        assert_eq!(args("packages").unwrap().path, "packages");
        assert!(!args("tests").unwrap().tests);
    }

    #[test]
    fn a_wrong_flag_says_what_is_wrong() {
        assert_eq!(
            args("--depth 0"),
            Err("--depth must be a whole number from 1: 0".into())
        );
        assert_eq!(
            args("--depth a"),
            Err("--depth must be a whole number from 1: a".into())
        );
        assert_eq!(args("--include"), Err("--include needs a value".into()));
        assert_eq!(
            args("--colors"),
            Err(
                "unknown option --colors: sugomi map knows --depth, --include, --exclude, \
                 --files, --packages, --tests, --focus, --reaches and --format"
                    .into()
            )
        );
        assert_eq!(
            args("--format svg"),
            Err("--format must be mermaid, dot or html: svg".into())
        );
        assert_eq!(args("--focus"), Err("--focus needs a value".into()));
        assert_eq!(
            args("src lib"),
            Err("two folders to draw: src and lib".into())
        );
        assert_eq!(
            args("--include ["),
            Err("--include [ is no glob: unclosed character class; missing ']'".into())
        );
    }
}

//! CODEOWNERS: who owns each file, as GitHub reads it. The last line whose pattern matches a
//! file names its owners, and a line with no owner leaves the file to nobody.

use std::path::Path;

use globset::{GlobBuilder, GlobMatcher};

/// Where GitHub looks for CODEOWNERS, in its order.
const PLACES: [&str; 3] = [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"];

/// The lines of a CODEOWNERS file.
#[derive(Clone, Debug, Default)]
pub struct Codeowners {
    /// Where it is, from the root.
    pub path: String,
    lines: Vec<(Vec<GlobMatcher>, Vec<String>)>,
}

impl Codeowners {
    /// The CODEOWNERS of the project at `root`, if it has one.
    pub fn load(root: &Path) -> Option<Self> {
        PLACES.iter().find_map(|path| {
            let text = std::fs::read_to_string(root.join(path)).ok()?;
            Some(Self::parse(path, &text))
        })
    }

    /// The lines of `text`, but comments, blank lines and patterns that are no glob.
    pub fn parse(path: &str, text: &str) -> Self {
        let lines = text
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let pattern = words.next().filter(|word| !word.starts_with('#'))?;
                let owners = words.take_while(|word| !word.starts_with('#'));
                let globs = globs(pattern)
                    .iter()
                    .map(|glob| {
                        let glob = GlobBuilder::new(glob).literal_separator(true).build();
                        glob.map(|glob| glob.compile_matcher())
                    })
                    .collect::<Result<_, _>>()
                    .ok()?;
                Some((globs, owners.map(String::from).collect()))
            })
            .collect();
        Self {
            path: path.to_string(),
            lines,
        }
    }

    /// The owners of `file`: those of the last line that matches it, none when that line names
    /// none or no line does.
    pub fn owners(&self, file: &str) -> Option<&[String]> {
        let (_, owners) = (self.lines.iter().rev())
            .find(|(globs, _)| globs.iter().any(|glob| glob.is_match(file)))?;
        (!owners.is_empty()).then_some(owners.as_slice())
    }
}

/// The globs of a pattern of CODEOWNERS, as gitignore reads it: one with a `/` but at its end is
/// anchored at the root, one without matches at any depth, and a folder holds what is under it.
fn globs(pattern: &str) -> Vec<String> {
    let folder = pattern.ends_with('/');
    let pattern = pattern.trim_end_matches('/');
    let anchored = pattern.contains('/');
    let pattern = pattern.trim_start_matches('/');
    let base = match anchored {
        true => pattern.to_string(),
        false => format!("**/{pattern}"),
    };
    match folder {
        true => vec![format!("{base}/**")],
        false => vec![base.clone(), format!("{base}/**")],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_matching_line_names_the_owners_and_one_without_owners_names_none() {
        let owners = Codeowners::parse(
            "CODEOWNERS",
            "# comment\n\n*.js @all # trailing\n/src/ @src\nlib/*.js @lib\nvendor @v\ngen/\n[x @bad\n",
        );
        let of = |file: &str| owners.owners(file).map(<[String]>::to_vec);
        assert_eq!(of("a.js"), Some(vec!["@all".to_string()]));
        assert_eq!(of("src/a/b.ts"), Some(vec!["@src".to_string()]));
        assert_eq!(of("lib/a.js"), Some(vec!["@lib".to_string()]));
        assert_eq!(of("lib/deep/a.js"), Some(vec!["@all".to_string()]));
        assert_eq!(of("x/vendor/y.ts"), Some(vec!["@v".to_string()]));
        assert_eq!(of("gen/y.ts"), None);
        assert_eq!(of("other.ts"), None);
    }
}

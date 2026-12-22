//! The diagrams in a Markdown file: what is between `<!-- sugomi:map:start ... -->` and
//! `<!-- sugomi:map:end -->`, outside code blocks.

use crate::options::{Format, Options};

/// One diagram of a Markdown file.
#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    /// The line of its start marker, from 1.
    pub line: usize,
    pub options: Options,
    /// Whether what the file has is the diagram drawn now.
    pub current: bool,
}

/// `text` with each diagram drawn anew by `draw`, and the diagrams. Fails with the line of a
/// marker that is wrong, or of the diagram `draw` fails for.
pub fn redraw(
    text: &str,
    mut draw: impl FnMut(&Options) -> Result<String, String>,
) -> Result<(String, Vec<Block>), String> {
    let mut out = String::with_capacity(text.len());
    let mut blocks = Vec::new();
    // The fence of the code block the line is in, and the diagram: its line, options and text.
    let mut fence: Option<&str> = None;
    let mut open: Option<(usize, Options, String)> = None;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let number = index + 1;
        let trimmed = line.trim();
        if let Some(words) = trimmed
            .strip_prefix("<!-- sugomi:map:start")
            .and_then(|rest| rest.strip_suffix("-->"))
            .filter(|_| fence.is_none())
        {
            if let Some((start, ..)) = open {
                return Err(format!(
                    "line {number}: {START} inside the diagram of line {start}"
                ));
            }
            let options = Options::from_args(words.split_whitespace())
                .and_then(|options| match options.format {
                    Format::Mermaid => Ok(options),
                    Format::Dot => Err(only_print("dot")),
                    Format::Html => Err(only_print("html")),
                })
                .map_err(|error| format!("line {number}: {error}"))?;
            out += line;
            open = Some((number, options, String::new()));
            continue;
        }
        if trimmed == END && fence.is_none() {
            let Some((start, options, old)) = open.take() else {
                return Err(format!("line {number}: {END} has no {START} before it"));
            };
            let diagram = draw(&options).map_err(|error| format!("line {start}: {error}"))?;
            let new = format!("```mermaid\n{diagram}```\n");
            blocks.push(Block {
                line: start,
                options,
                current: new == old,
            });
            out += &new;
            out += line;
            continue;
        }
        match &mut open {
            Some((.., old)) => *old += line,
            None => {
                let marker = trimmed
                    .get(..3)
                    .filter(|start| matches!(*start, "```" | "~~~"));
                match (fence, marker) {
                    (None, Some(marker)) => fence = Some(marker),
                    (Some(open), Some(marker)) if open == marker => fence = None,
                    _ => {}
                }
                out += line;
            }
        }
    }
    match open {
        Some((start, ..)) => Err(format!("line {start}: {START} has no {END} after it")),
        None => Ok((out, blocks)),
    }
}

const START: &str = "<!-- sugomi:map:start -->";
const END: &str = "<!-- sugomi:map:end -->";

/// Why a diagram in Markdown may not be written in `format`.
fn only_print(format: &str) -> String {
    format!("a diagram in Markdown is Mermaid: --format {format} only goes with --print")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a diagram that names its options' path.
    fn draw(options: &Options) -> Result<String, String> {
        match options.path.as_str() {
            "broken" => Err("no module to draw".into()),
            path => Ok(format!("flowchart LR\n  n0[\"{path}\"]\n")),
        }
    }

    #[test]
    fn each_diagram_is_drawn_between_its_markers() {
        let text = "# App\n\n<!-- sugomi:map:start -->\n<!-- sugomi:map:end -->\n\nText.\n\n\
                    <!-- sugomi:map:start src --depth 1 -->\nold\n<!-- sugomi:map:end -->\n";
        let (drawn, blocks) = redraw(text, draw).unwrap();
        assert_eq!(
            drawn,
            "# App\n\n<!-- sugomi:map:start -->\n```mermaid\nflowchart LR\n  n0[\"\"]\n```\n\
             <!-- sugomi:map:end -->\n\nText.\n\n<!-- sugomi:map:start src --depth 1 -->\n```mermaid\n\
             flowchart LR\n  n0[\"src\"]\n```\n<!-- sugomi:map:end -->\n"
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!((blocks[0].line, blocks[0].current), (3, false));
        assert_eq!(blocks[1].options.depth, Some(1));
        assert_eq!(redraw(&drawn, draw).unwrap().0, drawn);
        assert!(
            redraw(&drawn, draw)
                .unwrap()
                .1
                .iter()
                .all(|block| block.current)
        );
    }

    #[test]
    fn markers_in_a_code_block_or_inside_a_line_are_no_diagram() {
        let text = "```md\n<!-- sugomi:map:start -->\n<!-- sugomi:map:end -->\n```\n\
                    Write `<!-- sugomi:map:start -->` on a line.\n~~~\n<!-- sugomi:map:end -->\n~~~\n";
        assert_eq!(redraw(text, draw), Ok((text.to_string(), Vec::new())));
    }

    #[test]
    fn the_markers_of_modmap_are_no_diagram() {
        let text = "<!-- modmap:start -->\nold\n<!-- modmap:end -->\n";
        assert_eq!(redraw(text, draw), Ok((text.to_string(), Vec::new())));
    }

    #[test]
    fn a_wrong_marker_says_its_line() {
        let wrong = |text: &str| redraw(text, draw).unwrap_err();
        assert_eq!(
            wrong("a\n<!-- sugomi:map:start -->\nb\n"),
            "line 2: <!-- sugomi:map:start --> has no <!-- sugomi:map:end --> after it"
        );
        assert_eq!(
            wrong("<!-- sugomi:map:end -->\n"),
            "line 1: <!-- sugomi:map:end --> has no <!-- sugomi:map:start --> before it"
        );
        assert_eq!(
            wrong("<!-- sugomi:map:start -->\n<!-- sugomi:map:start -->\n"),
            "line 2: <!-- sugomi:map:start --> inside the diagram of line 1"
        );
        assert_eq!(
            wrong("<!-- sugomi:map:start --depth x -->\n<!-- sugomi:map:end -->\n"),
            "line 1: --depth must be a whole number from 1: x"
        );
        assert_eq!(
            wrong("<!-- sugomi:map:start --format dot -->\n<!-- sugomi:map:end -->\n"),
            "line 1: a diagram in Markdown is Mermaid: --format dot only goes with --print"
        );
        assert_eq!(
            wrong("<!-- sugomi:map:start --format html -->\n<!-- sugomi:map:end -->\n"),
            "line 1: a diagram in Markdown is Mermaid: --format html only goes with --print"
        );
        assert_eq!(
            wrong("\n<!-- sugomi:map:start broken -->\n<!-- sugomi:map:end -->\n"),
            "line 2: no module to draw"
        );
    }
}

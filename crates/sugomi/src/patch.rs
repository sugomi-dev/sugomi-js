//! The patches of Codex's `apply_patch`: which files they write and the text each would have.
//!
//! ```text
//! *** Begin Patch
//! *** Add File: src/new.ts
//! +export const a = 1;
//! *** Update File: src/old.ts
//! *** Move to: src/moved.ts
//! @@ export function f() {
//! -  return 1;
//! +  return 2;
//! *** Delete File: src/gone.ts
//! *** End Patch
//! ```

/// A file a patch writes: added whole, or updated (and maybe moved) by hunks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The file written.
    pub path: String,
    /// The file it is read from: itself, or where it was before a move.
    pub from: String,
    /// The lines of an added file; `None` for an update.
    added: Option<Vec<String>>,
    hunks: Vec<Hunk>,
}

/// Lines to find and what replaces them, below the line `context` names when it is given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Hunk {
    context: Option<String>,
    old: Vec<String>,
    new: Vec<String>,
}

impl Change {
    /// The text the file would have, from its text `before`; `None` when a hunk does not apply,
    /// which Codex refuses too.
    pub fn apply(&self, before: &str) -> Option<String> {
        if let Some(lines) = &self.added {
            return Some(lines.join("\n"));
        }
        let mut text = before.to_string();
        for hunk in &self.hunks {
            let new = hunk.new.join("\n");
            if hunk.old.is_empty() {
                // Lines added alone go below the line of the context, else at the end.
                let at = (hunk.context.as_deref())
                    .and_then(|context| text.find(context).map(|at| at + context.len()))
                    .map(|at| text[at..].find('\n').map_or(text.len(), |end| at + end));
                let at = at.unwrap_or(text.len());
                text.insert_str(at, &format!("\n{new}"));
                continue;
            }
            let old = hunk.old.join("\n");
            if !text.contains(&old) {
                return None;
            }
            text = text.replacen(&old, &new, 1);
        }
        Some(text)
    }
}

/// The files `patch` adds or updates, in order; a deleted file is written by nobody.
pub fn changes(patch: &str) -> Vec<Change> {
    let mut changes: Vec<Change> = Vec::new();
    // Whether the lines that follow belong to the last change, which a deletion ends.
    let mut open = false;
    for line in patch.lines() {
        if let Some(path) = line.strip_prefix("*** Add File: ") {
            changes.push(Change {
                path: path.to_string(),
                from: path.to_string(),
                added: Some(Vec::new()),
                hunks: Vec::new(),
            });
            open = true;
        } else if let Some(path) = line.strip_prefix("*** Update File: ") {
            changes.push(Change {
                path: path.to_string(),
                from: path.to_string(),
                added: None,
                hunks: Vec::new(),
            });
            open = true;
        } else if line.starts_with("*** Delete File: ") {
            open = false;
        } else if let (Some(path), true) = (line.strip_prefix("*** Move to: "), open) {
            changes.last_mut().expect("open").path = path.to_string();
        } else if line.starts_with("***") || !open {
            // `*** Begin Patch`, `*** End Patch`, `*** End of File`, or a line of a deletion.
        } else {
            let change = changes.last_mut().expect("open");
            match &mut change.added {
                Some(lines) => lines.push(line.strip_prefix('+').unwrap_or(line).to_string()),
                None => hunk_line(&mut change.hunks, line),
            }
        }
    }
    changes
}

/// `line` of an update: a new hunk (`@@`), or a line kept (` `), taken out (`-`) or put in (`+`).
fn hunk_line(hunks: &mut Vec<Hunk>, line: &str) {
    if let Some(context) = line.strip_prefix("@@") {
        let context = context.trim();
        hunks.push(Hunk {
            context: (!context.is_empty()).then(|| context.to_string()),
            ..Hunk::default()
        });
        return;
    }
    if hunks.is_empty() {
        hunks.push(Hunk::default());
    }
    let hunk = hunks.last_mut().expect("a hunk");
    let (kind, text) = line.split_at(line.len().min(1));
    match kind {
        "-" => hunk.old.push(text.to_string()),
        "+" => hunk.new.push(text.to_string()),
        _ => {
            hunk.old.push(text.to_string());
            hunk.new.push(text.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_adds_updates_moves_and_deletes() {
        let patch = "*** Begin Patch\n*** Add File: a.ts\n+one\n+two\n\
                     *** Delete File: gone.ts\n-whatever\n\
                     *** Update File: b.ts\n*** Move to: c.ts\n keep\n-old\n+new\n\
                     @@ f() {\n+added\n*** End of File\n*** End Patch";
        let changes = changes(patch);
        let paths: Vec<(&str, &str)> = (changes.iter())
            .map(|c| (c.path.as_str(), c.from.as_str()))
            .collect();
        assert_eq!(paths, [("a.ts", "a.ts"), ("c.ts", "b.ts")]);
        assert_eq!(changes[0].apply("ignored").unwrap(), "one\ntwo");
        assert_eq!(
            changes[1].apply("keep\nold\nf() {\n}").unwrap(),
            "keep\nnew\nf() {\nadded\n}"
        );
        // The context of an addition alone is its last line when nothing follows it, and the end
        // of the file when it is not there.
        assert_eq!(
            changes[1].apply("keep\nold\nf() {").unwrap(),
            "keep\nnew\nf() {\nadded"
        );
        assert_eq!(changes[1].apply("keep\nold").unwrap(), "keep\nnew\nadded");
        assert_eq!(changes[1].apply("nothing"), None);
        // A blank line of a hunk is a line kept.
        let blank = super::changes("*** Update File: d.ts\n\n-x\n+y\n");
        assert_eq!(blank[0].apply("a\n\nx").unwrap(), "a\n\ny");
    }
}

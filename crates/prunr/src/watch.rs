//! `prunr check --watch`: the project's files are polled, and each change runs the check again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// What the files of a project look like: each one's size and last change.
type Snapshot = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

/// The project's files (what `prunr` walks), with their size and last change.
pub fn snapshot(root: &Path) -> Snapshot {
    sugomi_core::walk::files(root)
        .into_iter()
        .filter_map(|path| {
            let metadata = std::fs::metadata(&path).ok()?;
            Some((path, (metadata.len(), metadata.modified().ok())))
        })
        .collect()
}

/// The changes to a project: each item is a moment its files differ from the last one. It
/// ends when `sugomi.json` is gone, since there is nothing left to check.
pub struct Changes {
    root: PathBuf,
    last: Snapshot,
    interval: Duration,
}

impl Changes {
    pub fn new(root: &Path, interval: Duration) -> Self {
        Self {
            root: root.to_path_buf(),
            last: snapshot(root),
            interval,
        }
    }
}

impl Iterator for Changes {
    type Item = ();

    fn next(&mut self) -> Option<()> {
        loop {
            std::thread::sleep(self.interval);
            if !self.root.join(crate::config::FILE_NAME).exists() {
                return None;
            }
            let now = snapshot(&self.root);
            if now != self.last {
                self.last = now;
                return Some(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_a_file_added_removed_or_written_and_sugomi_json_gone_ends_them() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        std::fs::write(file("sugomi.json"), "{}").unwrap();
        std::fs::write(file("a.js"), "a").unwrap();
        let mut changes = Changes::new(dir.path(), Duration::from_millis(10));
        let before = snapshot(dir.path());
        std::fs::write(file("a.js"), "ab").unwrap();
        assert_ne!(snapshot(dir.path()), before, "a file written");
        assert_eq!(changes.next(), Some(()));
        // Written later: until then, each look finds nothing new and the wait goes on.
        let later = file("b.js");
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            std::fs::write(later, "b").unwrap();
        });
        assert_eq!(changes.next(), Some(()));
        writer.join().unwrap();
        std::fs::remove_file(file("sugomi.json")).unwrap();
        assert_eq!(changes.next(), None);
    }
}

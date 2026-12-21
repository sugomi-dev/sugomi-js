//! Which files are sources: JavaScript and TypeScript, in CommonJS, ESM or either, but not the
//! TypeScript declaration files.

use std::path::Path;

/// The extensions of the source files.
pub const EXTENSIONS: &[&str] = &["js", "cjs", "mjs", "jsx", "ts", "cts", "mts", "tsx"];

/// A TypeScript declaration file: it only declares types, so it is not part of the graph.
pub fn is_declaration(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    [".d.ts", ".d.cts", ".d.mts"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

/// A test, a mock or a fixture of one: under `test/`, `tests/`, `__tests__/` or `__mocks__/`,
/// or named `*.test.*` or `*.spec.*`. `file` is relative, with `/` separators.
pub fn is_test(file: &str) -> bool {
    let mut parts = file.split('/').rev();
    let name = parts.next().expect("a file has a name");
    name.contains(".test.")
        || name.contains(".spec.")
        || parts.any(|folder| matches!(folder, "test" | "tests" | "__tests__" | "__mocks__"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_files_are_told_apart_by_their_whole_suffix() {
        for declaration in ["types.d.ts", "lib/types.d.cts", "types.d.mts"] {
            assert!(is_declaration(Path::new(declaration)), "{declaration}");
        }
        for source in ["index.ts", "d.ts", "lib/types.d.js", "types.mts"] {
            assert!(!is_declaration(Path::new(source)), "{source}");
        }
    }

    #[test]
    fn tests_are_told_apart_by_their_name_or_their_folder() {
        for test in [
            "users.test.js",
            "src/users.spec.ts",
            "src/http/users.intg.spec.ts",
            "test/helpers.js",
            "packages/a/tests/setup.ts",
            "__tests__/users.js",
            "src/__mocks__/db.js",
        ] {
            assert!(is_test(test), "{test}");
        }
        for source in [
            "src/users.js",
            "src/testing.js",
            "latest/users.js",
            "src/spec.ts",
        ] {
            assert!(!is_test(source), "{source}");
        }
    }
}

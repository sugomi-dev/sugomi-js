//! Where a `require()` specifier points: a file, a package, or a Node.js builtin.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    File(PathBuf),
    /// A bare specifier, reduced to its package name (`lodash/fp` → `lodash`).
    Package(String),
    Builtin,
    /// A relative or absolute specifier that names no file.
    Unresolved,
}

pub struct Resolver {
    inner: oxc_resolver::Resolver,
    /// The same resolver without `tsconfig.json`: for when one cannot be loaded (it extends a
    /// package that is not installed), which would otherwise leave every specifier unresolved.
    plain: oxc_resolver::Resolver,
    workspaces: BTreeMap<String, PathBuf>,
}

impl Default for Resolver {
    fn default() -> Self {
        let strings = |items: &[&str]| items.iter().map(|item| item.to_string()).collect();
        let options = oxc_resolver::ResolveOptions {
            extensions: strings(&[
                ".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx", ".json", ".node",
                // A type import (also a JSDoc one) can point to a declaration file.
                ".d.ts", ".d.mts", ".d.cts",
            ]),
            extension_alias: vec![
                (
                    ".js".into(),
                    strings(&[".js", ".ts", ".tsx", ".jsx", ".d.ts"]),
                ),
                (".mjs".into(), strings(&[".mjs", ".mts", ".d.mts"])),
                (".cjs".into(), strings(&[".cjs", ".cts", ".d.cts"])),
            ],
            tsconfig: Some(oxc_resolver::TsconfigDiscovery::Auto),
            condition_names: strings(&["node", "import", "require", "default"]),
            ..oxc_resolver::ResolveOptions::default()
        };
        let plain = oxc_resolver::ResolveOptions {
            tsconfig: None,
            ..options.clone()
        };
        Self {
            inner: oxc_resolver::Resolver::new(options),
            plain: oxc_resolver::Resolver::new(plain),
            workspaces: BTreeMap::new(),
        }
    }
}

impl Resolver {
    /// Resolves `specifier` as Node.js (and TypeScript, for `paths`) would from the file `from`.
    /// A bare specifier is a package unless it resolves to a file outside `node_modules`.
    /// The packages of the repository, by name, with their directories: a specifier that names
    /// one resolves to its files when no `node_modules` links it (a checkout not installed).
    pub fn with_workspaces(mut self, packages: BTreeMap<String, PathBuf>) -> Self {
        self.workspaces = packages;
        self
    }

    pub fn resolve(&self, from: &Path, specifier: &str) -> Target {
        // `/x` is a path on every system, even where an absolute path needs a drive (Windows).
        let local = specifier.starts_with(['.', '#', '/']) || Path::new(specifier).is_absolute();
        // Bun's modules (`bun`, `bun:test`) are built in, like Node's, and a specifier with a
        // scheme (`data:`, `virtual:`, `https:`) is no package either.
        if !local
            && (specifier == "bun"
                || has_scheme(specifier)
                || nodejs_built_in_modules::is_nodejs_builtin_module(specifier))
        {
            return Target::Builtin;
        }
        let resolved = match self.inner.resolve_file(from, specifier) {
            Err(
                oxc_resolver::ResolveError::TsconfigNotFound(_)
                | oxc_resolver::ResolveError::TsconfigLoadFailed { .. }
                | oxc_resolver::ResolveError::TsconfigSelfReference(_)
                | oxc_resolver::ResolveError::TsconfigCircularExtend(_),
            ) => self.plain.resolve_file(from, specifier),
            resolved => resolved,
        };
        // A file a bundler compiles (`.mdx`, `.vue`) has the tsconfig `paths` of the TypeScript
        // beside it, though the tsconfig includes only scripts.
        let compiled = from.extension().is_some_and(|ext| {
            matches!(
                ext.to_str(),
                Some("mdx" | "md" | "vue" | "svelte" | "astro")
            )
        });
        let resolved = match resolved {
            Err(_) if !local && compiled => self
                .inner
                .resolve_file(from.with_extension("ts"), specifier),
            resolved => resolved,
        };
        match resolved {
            Ok(resolution) if local || !in_node_modules(resolution.path()) => {
                Target::File(canonical(resolution.path()))
            }
            _ if local => Target::Unresolved,
            _ => self
                .workspace_file(specifier)
                .map(Target::File)
                .unwrap_or_else(|| Target::Package(package_name(specifier).to_string())),
        }
    }

    /// The file of a package of the repository that `specifier` names, as the package would
    /// resolve it once installed: from its own folder, which reads its `exports`, and else by its
    /// path in the folder (its `main`, a file, its `index`).
    fn workspace_file(&self, specifier: &str) -> Option<PathBuf> {
        let name = package_name(specifier);
        let dir = self.workspaces.get(name)?;
        let manifest = dir.join("package.json");
        // Segment by segment: no `/` mixed into a Windows path, and no separator after the folder
        // when the specifier names the package itself.
        let in_package = specifier[name.len()..]
            .split('/')
            .filter(|segment| !segment.is_empty())
            .fold(dir.clone(), |path, segment| path.join(segment));
        self.inner
            .resolve_file(&manifest, specifier)
            .or_else(|_| {
                self.inner
                    .resolve_file(&manifest, &in_package.to_string_lossy())
            })
            .ok()
            .map(|resolution| canonical(resolution.path()))
    }
}

/// `data:...`, `virtual:...`: a URL scheme before anything else.
fn has_scheme(specifier: &str) -> bool {
    specifier.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

fn in_node_modules(path: &Path) -> bool {
    path.components()
        .any(|component| component.as_os_str() == "node_modules")
}

/// The canonical form of a path that exists, without the `\\?\` prefix Windows adds.
pub fn canonical(path: &Path) -> PathBuf {
    dunce::canonicalize(path).expect("the path exists")
}

/// `@scope/name/sub` → `@scope/name`, `name/sub` → `name`.
pub fn package_name(specifier: &str) -> &str {
    let segments = if specifier.starts_with('@') { 2 } else { 1 };
    match specifier.match_indices('/').nth(segments - 1) {
        Some((end, _)) => &specifier[..end],
        None => specifier,
    }
}

/// The name a builtin module is known by, however it is written: `node:fs` for `fs` and
/// `node:fs`. Any other specifier is its own name.
pub fn builtin_name(specifier: &str) -> String {
    let bare = specifier.strip_prefix("node:").unwrap_or(specifier);
    if nodejs_built_in_modules::is_nodejs_builtin_module(bare) {
        format!("node:{bare}")
    } else {
        specifier.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("lib/dir")).unwrap();
        for file in ["index.js", "lib/a.js", "lib/data.json", "lib/dir/index.js"] {
            std::fs::write(root.join(file), "").unwrap();
        }
        dir
    }

    fn resolve(root: &Path, specifier: &str) -> Target {
        Resolver::default().resolve(&root.join("index.js"), specifier)
    }

    fn file(root: &Path, path: &str) -> Target {
        Target::File(dunce::canonicalize(root).unwrap().join(path))
    }

    #[test]
    fn a_declaration_file_resolves() {
        let dir = project();
        std::fs::create_dir_all(dir.path().join("types")).unwrap();
        std::fs::write(dir.path().join("types/index.d.ts"), "").unwrap();
        assert_eq!(
            resolve(dir.path(), "./types"),
            file(dir.path(), "types/index.d.ts")
        );
    }

    #[test]
    fn a_tsconfig_that_cannot_be_loaded_does_not_stop_resolution() {
        for tsconfig in [
            r#"{ "extends": "@not-installed/tsconfig/base.json" }"#,
            "{ nope",
        ] {
            let dir = project();
            std::fs::write(dir.path().join("tsconfig.json"), tsconfig).unwrap();
            assert_eq!(resolve(dir.path(), "./lib/a"), file(dir.path(), "lib/a.js"));
            assert_eq!(resolve(dir.path(), "./lib/gone"), Target::Unresolved);
        }
    }

    #[test]
    fn a_relative_specifier_resolves_like_node() {
        let dir = project();
        let root = dir.path();
        assert_eq!(resolve(root, "./lib/a"), file(root, "lib/a.js"));
        assert_eq!(resolve(root, "./lib/a.js"), file(root, "lib/a.js"));
        assert_eq!(resolve(root, "./lib/data"), file(root, "lib/data.json"));
        assert_eq!(resolve(root, "./lib/dir"), file(root, "lib/dir/index.js"));
    }

    #[test]
    fn it_resolves_from_the_requiring_file_directory() {
        let dir = project();
        let root = dir.path();
        let from = root.join("lib/dir/index.js");
        assert_eq!(
            Resolver::default().resolve(&from, "../a"),
            file(root, "lib/a.js")
        );
    }

    #[test]
    fn an_absolute_specifier_resolves() {
        let dir = project();
        let root = dir.path();
        let absolute = root.join("lib/a.js");
        assert_eq!(
            resolve(root, absolute.to_str().unwrap()),
            file(root, "lib/a.js")
        );
    }

    fn typescript_project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for (path, content) in [
            ("index.ts", ""),
            ("src/math.ts", ""),
            ("src/view.tsx", ""),
            ("src/lib/format.ts", ""),
            ("src/internal.mts", ""),
            ("node_modules/pkg/package.json", r#"{ "main": "index.js" }"#),
            ("node_modules/pkg/index.js", ""),
            (
                "tsconfig.json",
                r#"{ "compilerOptions": { "baseUrl": ".", "paths": { "@/*": ["src/*"] } } }"#,
            ),
            (
                "package.json",
                r##"{ "imports": { "#internal": "./src/internal.mts" } }"##,
            ),
        ] {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        dir
    }

    #[test]
    fn typescript_files_resolve_with_or_without_a_javascript_extension() {
        let dir = typescript_project();
        let root = dir.path();
        let resolve = |specifier| Resolver::default().resolve(&root.join("index.ts"), specifier);
        assert_eq!(resolve("./src/math"), file(root, "src/math.ts"));
        assert_eq!(resolve("./src/math.js"), file(root, "src/math.ts"));
        assert_eq!(resolve("./src/view.js"), file(root, "src/view.tsx"));
        assert_eq!(
            resolve("./src/internal.mjs"),
            file(root, "src/internal.mts")
        );
    }

    #[test]
    fn tsconfig_paths_and_package_imports_resolve_to_files() {
        let dir = typescript_project();
        let root = dir.path();
        let resolve = |specifier| Resolver::default().resolve(&root.join("index.ts"), specifier);
        assert_eq!(resolve("@/lib/format"), file(root, "src/lib/format.ts"));
        assert_eq!(resolve("#internal"), file(root, "src/internal.mts"));
        assert_eq!(resolve("#missing"), Target::Unresolved);
        assert_eq!(resolve("pkg"), Target::Package("pkg".into()));
        assert_eq!(resolve("@/missing"), Target::Package("@/missing".into()));
    }

    #[test]
    fn a_compiled_file_the_tsconfig_does_not_include_has_its_paths_too() {
        // The bundler resolves an `.mdx` page as it does the TypeScript beside it, though the
        // tsconfig only includes `**/*.ts` (Fumadocs, Next.js).
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(
            root.join("tsconfig.json"),
            r#"{ "compilerOptions": { "paths": { "@/*": ["./*"] } }, "include": ["**/*.ts"] }"#,
        )
        .unwrap();
        std::fs::create_dir_all(root.join("components")).unwrap();
        std::fs::create_dir_all(root.join("content")).unwrap();
        std::fs::write(root.join("components/image.ts"), "").unwrap();
        std::fs::write(root.join("content/page.mdx"), "").unwrap();
        let resolver = Resolver::default();
        assert_eq!(
            resolver.resolve(&root.join("content/page.mdx"), "@/components/image"),
            file(root, "components/image.ts")
        );
        assert_eq!(
            resolver.resolve(&root.join("content/page.mdx"), "@/components/missing"),
            Target::Package("@/components".into())
        );
    }

    /// A monorepo whose packages are not installed: no `node_modules` links them.
    fn monorepo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, content) in [
            ("apps/web/index.ts", ""),
            (
                "packages/ui/package.json",
                r#"{ "name": "@acme/ui", "exports": { ".": "./src/index.ts", "./button": "./src/button.ts" } }"#,
            ),
            ("packages/ui/src/index.ts", ""),
            ("packages/ui/src/button.ts", ""),
            (
                "packages/lib/package.json",
                r#"{ "name": "@acme/lib", "main": "./src/main.ts" }"#,
            ),
            ("packages/lib/src/main.ts", ""),
            ("packages/lib/src/util.ts", ""),
            ("packages/plain/package.json", r#"{ "name": "plain" }"#),
            ("packages/plain/index.js", ""),
        ] {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        dir
    }

    fn workspaces(root: &Path) -> BTreeMap<String, PathBuf> {
        [
            ("@acme/ui", "packages/ui"),
            ("@acme/lib", "packages/lib"),
            ("plain", "packages/plain"),
        ]
        .into_iter()
        .map(|(name, dir)| (name.to_string(), root.join(dir)))
        .collect()
    }

    #[test]
    fn a_package_of_the_repository_resolves_to_its_files_though_not_installed() {
        let dir = monorepo();
        let root = dir.path();
        let resolver = Resolver::default().with_workspaces(workspaces(root));
        let resolve = |specifier| resolver.resolve(&root.join("apps/web/index.ts"), specifier);
        // Its `exports`, as Node.js would read them once installed.
        assert_eq!(resolve("@acme/ui"), file(root, "packages/ui/src/index.ts"));
        assert_eq!(
            resolve("@acme/ui/button"),
            file(root, "packages/ui/src/button.ts")
        );
        // Without `exports`: its `main`, any file by its path, and else its `index`.
        assert_eq!(resolve("@acme/lib"), file(root, "packages/lib/src/main.ts"));
        assert_eq!(
            resolve("@acme/lib/src/util"),
            file(root, "packages/lib/src/util.ts")
        );
        assert_eq!(resolve("plain"), file(root, "packages/plain/index.js"));
        // A file it does not have, and a package that is not one of the repository's.
        assert_eq!(
            resolve("@acme/lib/missing"),
            Target::Package("@acme/lib".into())
        );
        assert_eq!(resolve("lodash"), Target::Package("lodash".into()));
    }

    #[test]
    fn without_its_workspaces_a_package_of_the_repository_is_a_package() {
        let dir = monorepo();
        let root = dir.path();
        assert_eq!(
            Resolver::default().resolve(&root.join("apps/web/index.ts"), "@acme/ui"),
            Target::Package("@acme/ui".into())
        );
    }

    #[test]
    fn a_missing_file_is_unresolved() {
        let dir = project();
        assert_eq!(resolve(dir.path(), "./nope"), Target::Unresolved);
    }

    #[test]
    fn a_builtin_is_named_with_its_prefix() {
        assert_eq!(builtin_name("fs"), "node:fs");
        assert_eq!(builtin_name("node:fs/promises"), "node:fs/promises");
        assert_eq!(builtin_name("bun:test"), "bun:test");
        assert_eq!(builtin_name("axios"), "axios");
    }

    #[test]
    fn builtins_are_recognized_with_and_without_the_prefix() {
        let dir = project();
        for specifier in ["fs", "node:fs", "fs/promises", "node:test"] {
            assert_eq!(
                resolve(dir.path(), specifier),
                Target::Builtin,
                "{specifier}"
            );
        }
    }

    #[test]
    fn a_bare_specifier_is_reduced_to_its_package_name() {
        let dir = project();
        let root = dir.path();
        assert_eq!(resolve(root, "lodash"), Target::Package("lodash".into()));
        assert_eq!(resolve(root, "lodash/fp"), Target::Package("lodash".into()));
        assert_eq!(
            resolve(root, "@scope/pkg"),
            Target::Package("@scope/pkg".into())
        );
        assert_eq!(
            resolve(root, "@scope/pkg/sub"),
            Target::Package("@scope/pkg".into())
        );
    }
}

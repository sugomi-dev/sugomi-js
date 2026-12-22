//! The modules a source imports: `import`, `export ... from`, `import()`, `require()`,
//! TypeScript's `import x = require()` and JSDoc's `{import("./x").T}`, each with whether it
//! only brings types.

use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, TSModuleReference};
use oxc_ast::{AstKind, Comment};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;

/// One module a source imports.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Import {
    /// As written: `./db`, `lodash/fp`.
    pub specifier: String,
    /// Gone once TypeScript compiles: `import type`, every name imported is a type, or an
    /// import in a JSDoc type.
    pub type_only: bool,
    /// The line it is on, from 1.
    pub line: u32,
    /// Made with `import()`, which loads the module when the call runs.
    pub dynamic: bool,
}

/// The modules the program of `semantic` imports, in the order they appear. A specifier only
/// known at runtime (`require(name)`) is left out.
pub fn imports(semantic: &Semantic) -> Vec<Import> {
    let source = semantic.source_text();
    let mut found: Vec<(u32, String, bool, bool)> = semantic
        .nodes()
        .iter()
        .filter_map(|node| {
            let (specifier, type_only) = import_at(semantic, node.kind())?;
            let dynamic = matches!(node.kind(), AstKind::ImportExpression(_));
            Some((node.kind().span().start, specifier, type_only, dynamic))
        })
        .collect();
    found.extend(
        jsdoc_imports(source, semantic.comments())
            .into_iter()
            .map(|import| (import.offset, import.specifier, true, false)),
    );
    found.sort_by_key(|(offset, ..)| *offset);
    let newlines: Vec<usize> = source.match_indices('\n').map(|(at, _)| at).collect();
    found
        .into_iter()
        .map(|(offset, specifier, type_only, dynamic)| Import {
            specifier,
            type_only,
            line: newlines.partition_point(|&at| at < offset as usize) as u32 + 1,
            dynamic,
        })
        .collect()
}

/// Whether the program of `semantic` imports a module named only at runtime: `import(name)`,
/// `require(name)`. Who it imports is a question nobody can answer by reading it.
pub fn opaque(semantic: &Semantic) -> bool {
    semantic.nodes().iter().any(|node| match node.kind() {
        AstKind::ImportExpression(expression) => literal(&expression.source).is_none(),
        AstKind::CallExpression(call) => {
            matches!(&call.callee, Expression::Identifier(callee)
                if callee.name == "require" && semantic.is_reference_to_global_variable(callee))
                && (call.arguments.first())
                    .and_then(|argument| literal(argument.as_expression()?))
                    .is_none()
        }
        _ => false,
    })
}

/// The specifier `kind` imports and whether only for types, when it is an import.
fn import_at(semantic: &Semantic, kind: AstKind) -> Option<(String, bool)> {
    let import = |specifier: String, type_only| (specifier, type_only);
    match kind {
        AstKind::ImportDeclaration(declaration) => {
            let specifiers = declaration
                .specifiers
                .as_deref()
                .map_or(&[][..], |s| s.as_slice());
            let every_name_is_a_type = !specifiers.is_empty()
                && specifiers.iter().all(|specifier| {
                    matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(named)
                            if named.import_kind.is_type())
                });
            Some(import(
                declaration.source.value.display().to_string(),
                declaration.import_kind.is_type() || every_name_is_a_type,
            ))
        }
        AstKind::ExportFromDeclaration(export) => Some(import(
            export.source.value.display().to_string(),
            export.export_kind.is_type()
                || (!export.specifiers.is_empty()
                    && export.specifiers.iter().all(|s| s.export_kind.is_type())),
        )),
        AstKind::ExportAllDeclaration(export) => Some(import(
            export.source.value.display().to_string(),
            export.export_kind.is_type(),
        )),
        AstKind::ImportExpression(expression) => Some(import(literal(&expression.source)?, false)),
        AstKind::CallExpression(call) => {
            let Expression::Identifier(callee) = &call.callee else {
                return None;
            };
            if callee.name != "require" || !semantic.is_reference_to_global_variable(callee) {
                return None;
            }
            Some(import(
                literal(call.arguments.first()?.as_expression()?)?,
                false,
            ))
        }
        AstKind::TSImportEqualsDeclaration(declaration) => {
            let TSModuleReference::ExternalModuleReference(reference) =
                &declaration.module_reference
            else {
                return None;
            };
            Some(import(
                reference.expression.value.display().to_string(),
                declaration.import_kind.is_type(),
            ))
        }
        _ => None,
    }
}

/// An `import("./x")` in the type of a JSDoc tag: `@param {import("./x").T} t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsdocImport {
    pub specifier: String,
    /// The name read from it, `T`; none when the whole module is the type.
    pub member: Option<String>,
    /// Where `import(` starts in the source.
    pub offset: u32,
}

/// The `import("./x")`s in the types of the JSDoc comments of `source`, in the order they
/// appear. One outside a `{type}`, in the text of the comment, is no import.
pub fn jsdoc_imports(source: &str, comments: &[Comment]) -> Vec<JsdocImport> {
    let mut found = Vec::new();
    for comment in comments.iter().filter(|comment| comment.is_jsdoc()) {
        let start = comment.span.start as usize;
        let text = &source[start..comment.span.end as usize];
        let types = type_expressions(text);
        let in_type = |at: usize| types.iter().any(|(from, to)| *from < at && at < *to);
        for (at, _) in text.match_indices("import(").filter(|(at, _)| in_type(*at)) {
            let inner = text[at + "import(".len()..].trim_start();
            let Some(quote) = inner
                .chars()
                .next()
                .filter(|c| matches!(c, '"' | '\'' | '`'))
            else {
                continue;
            };
            let Some(length) = inner[1..].find(quote) else {
                continue;
            };
            let Some(after) = inner[length + 2..].trim_start().strip_prefix(')') else {
                continue;
            };
            let member: String = after
                .strip_prefix('.')
                .unwrap_or_default()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
                .collect();
            found.push(JsdocImport {
                specifier: inner[1..1 + length].to_string(),
                member: (!member.is_empty()).then_some(member),
                offset: (start + at) as u32,
            });
        }
    }
    found
}

/// The spans of the `{type}`s of the tags of a JSDoc comment's `text`.
fn type_expressions(text: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    for (at, _) in text.match_indices('@') {
        let tag = text[at + 1..].trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let rest = tag.trim_start();
        if !rest.starts_with('{') || tag.len() == text.len() - at - 1 {
            continue;
        }
        let open = text.len() - rest.len();
        let mut depth = 0;
        for (offset, c) in text[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => continue,
            }
            if depth == 0 {
                ranges.push((open, open + offset));
                break;
            }
        }
    }
    ranges
}

/// The text of a specifier written in the code: a string, or a template without expressions.
fn literal(expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(literal) => Some(literal.value.display().to_string()),
        Expression::TemplateLiteral(template) => template
            .single_quasi()
            .map(|quasi| quasi.display().to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn found(source: &str, path: &str) -> Vec<(String, bool)> {
        crate::parse::parse(source, Path::new(path), |_, semantic| imports(semantic))
            .unwrap()
            .into_iter()
            .map(|import| (import.specifier, import.type_only))
            .collect()
    }

    fn runtime(specifiers: &[&str]) -> Vec<(String, bool)> {
        specifiers.iter().map(|s| (s.to_string(), false)).collect()
    }

    #[test]
    fn an_import_named_only_at_runtime_is_opaque() {
        let opaque = |source: &str| {
            crate::parse::parse(source, Path::new("a.js"), |_, semantic| {
                super::opaque(semantic)
            })
            .unwrap()
        };
        assert!(opaque("import(name);"));
        assert!(opaque("require(name);"));
        assert!(opaque("require();"));
        assert!(!opaque("import('./a'); require('./b'); require(`./c`);"));
        assert!(!opaque("const require = f; require(name); load(name);"));
    }

    #[test]
    fn esm_imports_and_reexports() {
        let source = "import a from './a';\nimport './b';\nimport * as c from 'c';\n\
                      export { d } from './d';\nexport * from './e';\nexport * as f from './f';\n\
                      export const g = 1;";
        assert_eq!(
            found(source, "x.mjs"),
            runtime(&["./a", "./b", "c", "./d", "./e", "./f"])
        );
    }

    #[test]
    fn requires_and_dynamic_imports_with_a_static_specifier() {
        let source = "const a = require('./a');\nrequire(`./b`);\nimport('./c');\n\
                      require(name);\nimport(`./${name}`);\nrequire('./d', 1);";
        assert_eq!(
            found(source, "x.js"),
            runtime(&["./a", "./b", "./c", "./d"])
        );
    }

    #[test]
    fn an_import_call_is_dynamic_and_a_require_or_a_declaration_is_not() {
        let source = "import a from './a';\nconst b = import('./b');\nrequire('./c');\n\
                      export * from './d';";
        let dynamic: Vec<(String, bool)> =
            crate::parse::parse(source, Path::new("x.js"), |_, semantic| imports(semantic))
                .unwrap()
                .into_iter()
                .map(|import| (import.specifier, import.dynamic))
                .collect();
        assert_eq!(
            dynamic,
            [
                ("./a".to_string(), false),
                ("./b".to_string(), true),
                ("./c".to_string(), false),
                ("./d".to_string(), false),
            ]
        );
    }

    #[test]
    fn a_require_that_is_not_the_global_is_no_import() {
        let source = "function f(require) { require('./a'); }\nmodule.require('./b');";
        assert_eq!(found(source, "x.js"), runtime(&[]));
    }

    #[test]
    fn typescript_imports_of_types_only() {
        let source = "import type { A } from './a';\nimport { type B, type C } from './b';\n\
                      import { type D, e } from './d';\nimport f from './f';\n\
                      export type { G } from './g';\nexport { type H } from './h';\n\
                      export type * from './i';\nimport j = require('./j');\n\
                      import type k = require('./k');\nimport l = m.n;";
        assert_eq!(
            found(source, "x.ts"),
            [
                ("./a", true),
                ("./b", true),
                ("./d", false),
                ("./f", false),
                ("./g", true),
                ("./h", true),
                ("./i", true),
                ("./j", false),
                ("./k", true),
            ]
            .map(|(s, t)| (s.to_string(), t))
        );
    }

    #[test]
    fn an_import_in_the_type_of_a_jsdoc_tag_is_an_import_of_types() {
        let source = "/**\n * @param {import('./a').A} a\n * @returns {Promise<import(\"./b\")>}\n */\n\
                      function f(a) {}\n\
                      // @type {import('./c').C}\n\
                      /** See import('./d') and @type {import(name).E} and {import('./f'} */\n\
                      const g = require('./g');";
        assert_eq!(
            found(source, "x.js"),
            [("./a", true), ("./b", true), ("./g", false)].map(|(s, t)| (s.to_string(), t))
        );
    }

    #[test]
    fn each_import_knows_its_line() {
        let source = "import a from './a';\n\nconst b = require('./b');\n/** @type {import('./c')} */\n\
                      let c;\nexport * from './d';";
        let lines: Vec<(String, u32)> =
            crate::parse::parse(source, Path::new("x.js"), |_, semantic| imports(semantic))
                .unwrap()
                .into_iter()
                .map(|import| (import.specifier, import.line))
                .collect();
        assert_eq!(
            lines,
            [("./a", 1), ("./b", 3), ("./c", 4), ("./d", 6)].map(|(s, l)| (s.to_string(), l))
        );
    }

    #[test]
    fn a_jsdoc_import_knows_the_member_it_names() {
        let source =
            "/** @param {import('./a').A} a @param {import('./b')} b @type {import('./c'} */";
        let found = crate::parse::parse(source, Path::new("x.js"), |program, _| {
            jsdoc_imports(source, &program.comments)
        })
        .unwrap();
        let members: Vec<(&str, Option<&str>, u32)> = found
            .iter()
            .map(|import| {
                (
                    import.specifier.as_str(),
                    import.member.as_deref(),
                    import.offset,
                )
            })
            .collect();
        assert_eq!(members, [("./a", Some("A"), 12), ("./b", None, 39)]);
    }
}

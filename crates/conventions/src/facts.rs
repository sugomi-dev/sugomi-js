//! What the conventions ask of a source file: its named exports (their kind, the type each is
//! annotated with, and whether it only forwards another module), what it imports under which
//! name, what it calls, reads and renders, and whether it holds a test.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, Class, Declaration, Expression, FormalParameters, FunctionBody,
    ImportDeclarationSpecifier, ImportOrExportKind, ModuleExportName, Statement,
    StaticMemberExpression, TSType, TSTypeAnnotation, TSTypeName, VariableDeclarationKind,
};
use oxc_span::GetSpan;

/// A named export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    pub name: String,
    /// What declares it: `function`, `arrow`, `const`, `let`, `var`, `class`, `type`,
    /// `interface`, `enum` or `reexport`.
    pub tags: BTreeSet<&'static str>,
    /// The types it is annotated with: after the colon of a binding, or the `implements` of a
    /// class; whitespace removed.
    pub annotations: Vec<String>,
    /// How it only forwards another module, if it does: `reexport`, `alias` or `wrapper`.
    pub forward: Option<&'static str>,
    /// Whether it is a function: declared, or a function or an arrow bound to a name.
    pub callable: bool,
    /// The return type a callable declares, whitespace removed.
    pub returns: Option<String>,
}

/// The facts of a file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub exports: Vec<Export>,
    /// The specifier, as written, of each name it imports.
    pub imports: BTreeMap<String, String>,
    /// What it calls (`a.b`, `new A`), each at its first line.
    pub calls: BTreeMap<String, u32>,
    /// The dotted names it reads (`process.env.HOME` and `process.env`), each at its first line.
    pub reads: BTreeMap<String, u32>,
    /// The JSX elements it renders, each at its first line.
    pub renders: BTreeMap<String, u32>,
    /// The line of its `export default`, if it has one.
    pub default: Option<u32>,
    /// Each call with an argument that is a string literal: what it calls, its arguments (the
    /// text of each literal, `None` for anything else) and its line.
    pub named: Vec<(String, Vec<Option<String>>, u32)>,
}

impl Facts {
    /// Whether it exports something and only types: nothing a test could call.
    pub fn type_only(&self) -> bool {
        !self.exports.is_empty()
            && (self.exports.iter()).all(|export| {
                export
                    .tags
                    .iter()
                    .all(|tag| ["type", "interface"].contains(tag))
            })
    }

    /// Whether it calls `it` or `test`, as a test runner's file does.
    pub fn tests(&self) -> bool {
        self.calls.keys().any(|call| {
            let root = call.split('.').next().unwrap_or_default();
            root == "it" || root == "test"
        })
    }
}

/// The facts of `source`, read as `path` says; or the parser's error.
pub fn analyze(source: &str, path: &Path) -> Result<Facts, String> {
    sugomi_core::parse::parse(source, path, |program, semantic| {
        let lines: Vec<usize> = source.match_indices('\n').map(|(i, _)| i).collect();
        let line = |offset: u32| (lines.partition_point(|&i| i < offset as usize) + 1) as u32;
        let mut facts = Facts::default();
        for node in semantic.nodes().iter() {
            let (map, name, start) = match node.kind() {
                AstKind::CallExpression(call) => {
                    let args: Vec<Option<String>> = (call.arguments.iter())
                        .map(|argument| literal(argument.as_expression()?))
                        .collect();
                    if let (Some(callee), true) =
                        (dotted(&call.callee), args.iter().any(Option::is_some))
                    {
                        facts.named.push((callee, args, line(call.span.start)));
                    }
                    (&mut facts.calls, dotted(&call.callee), call.span.start)
                }
                AstKind::NewExpression(new) => {
                    let name = dotted(&new.callee).map(|name| format!("new {name}"));
                    (&mut facts.calls, name, new.span.start)
                }
                AstKind::StaticMemberExpression(member) => {
                    (&mut facts.reads, member_dotted(member), member.span.start)
                }
                AstKind::JSXOpeningElement(element) => {
                    let name = source
                        [element.name.span().start as usize..element.name.span().end as usize]
                        .to_string();
                    (&mut facts.renders, Some(name), element.span.start)
                }
                _ => continue,
            };
            if let Some(name) = name {
                map.entry(name).or_insert(line(start));
            }
        }
        let text = |span: oxc_span::Span| -> String {
            source[span.start as usize..span.end as usize]
                .split_whitespace()
                .collect()
        };
        // The names the file imports: what an alias or a wrapper forwards.
        let imported: BTreeSet<&str> = (program.body.iter())
            .filter_map(|statement| match statement {
                Statement::ImportDeclaration(import) => Some(import),
                _ => None,
            })
            .flat_map(|import| import.specifiers.iter().flatten())
            .map(|specifier| match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(s) => s.local.name.as_str(),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => s.local.name.as_str(),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => s.local.name.as_str(),
            })
            .collect();
        let mut declared: BTreeMap<String, Export> = BTreeMap::new();
        let mut exported: Vec<(String, String)> = Vec::new();
        let mut exports: Vec<Export> = Vec::new();
        for statement in &program.body {
            match statement {
                Statement::ImportDeclaration(import) => {
                    for specifier in import.specifiers.iter().flatten() {
                        let local = match specifier {
                            ImportDeclarationSpecifier::ImportSpecifier(s) => &s.local,
                            ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => &s.local,
                            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => &s.local,
                        };
                        let specifier = import.source.value.display().to_string();
                        facts.imports.insert(local.name.to_string(), specifier);
                    }
                }
                Statement::ExportDeclaration(export) => {
                    exports.extend(declarations(&export.declaration, &text, &imported));
                }
                Statement::ExportDefaultDeclaration(export) => {
                    facts.default = Some(line(export.span.start));
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in &export.specifiers {
                        let name = export_name(&specifier.exported);
                        exported.push((export_name(&specifier.local), name));
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    for specifier in &export.specifiers {
                        let types = export.export_kind == ImportOrExportKind::Type
                            || specifier.export_kind == ImportOrExportKind::Type;
                        exports.push(Export {
                            name: export_name(&specifier.exported),
                            tags: BTreeSet::from([if types { "type" } else { "reexport" }]),
                            annotations: Vec::new(),
                            forward: Some("reexport"),
                            callable: false,
                            returns: None,
                        });
                    }
                }
                Statement::ExportAllDeclaration(export) => {
                    let name = export
                        .exported
                        .as_ref()
                        .map_or("*".to_string(), export_name);
                    exports.push(Export {
                        name,
                        tags: BTreeSet::from(["reexport"]),
                        annotations: Vec::new(),
                        forward: Some("reexport"),
                        callable: false,
                        returns: None,
                    });
                }
                _ => {
                    if let Some(declaration) = statement.as_declaration() {
                        for export in declarations(declaration, &text, &imported) {
                            declared.insert(export.name.clone(), export);
                        }
                    }
                }
            }
        }
        for (local, name) in exported {
            let export = match declared.get(&local) {
                Some(declaration) => Export {
                    name,
                    ..declaration.clone()
                },
                // An imported name exported again only forwards its module.
                None => Export {
                    name,
                    tags: BTreeSet::from(["reexport"]),
                    annotations: Vec::new(),
                    forward: facts.imports.contains_key(&local).then_some("reexport"),
                    callable: false,
                    returns: None,
                },
            };
            exports.push(export);
        }
        facts.exports = exports;
        facts
    })
}

/// The text of a string literal, or of a template with nothing interpolated.
fn literal(expression: &Expression) -> Option<String> {
    match expression.without_parentheses() {
        Expression::StringLiteral(text) => Some(text.value.display().to_string()),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => Some(
            template
                .quasis
                .iter()
                .map(|q| q.value.raw.as_str())
                .collect(),
        ),
        _ => None,
    }
}

fn export_name(name: &ModuleExportName) -> String {
    name.name().to_string()
}

fn dotted(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Identifier(ident) => Some(ident.name.to_string()),
        Expression::StaticMemberExpression(member) => member_dotted(member),
        _ => None,
    }
}

fn member_dotted(member: &StaticMemberExpression) -> Option<String> {
    Some(format!(
        "{}.{}",
        dotted(&member.object)?,
        member.property.name
    ))
}

/// The bindings a declaration makes, as exports.
fn declarations(
    declaration: &Declaration,
    text: &dyn Fn(oxc_span::Span) -> String,
    imported: &BTreeSet<&str>,
) -> Vec<Export> {
    let imported_root = |expression: &Expression| {
        dotted(expression).is_some_and(|name| {
            imported.contains(name.split('.').next().expect("a name has a first part"))
        })
    };
    let export = |name: &str, tag: &'static str, annotations: Vec<String>, forward| Export {
        name: name.to_string(),
        tags: BTreeSet::from([tag]),
        annotations,
        forward,
        callable: false,
        returns: None,
    };
    let returns = |annotation: &Option<oxc_allocator::Box<TSTypeAnnotation>>| {
        (annotation.as_ref()).map(|annotation| text(annotation.type_annotation.span()))
    };
    match declaration {
        Declaration::VariableDeclaration(variables) => {
            let tag = match variables.kind {
                VariableDeclarationKind::Let => "let",
                VariableDeclarationKind::Var => "var",
                _ => "const",
            };
            let mut exports = Vec::new();
            for declarator in &variables.declarations {
                let BindingPattern::BindingIdentifier(ident) = &declarator.id else {
                    continue;
                };
                let annotations = (declarator.type_annotation.iter())
                    .map(|annotation| text(annotation.type_annotation.span()))
                    .collect();
                let mut export = export(&ident.name, tag, annotations, None);
                match &declarator.init {
                    Some(Expression::ArrowFunctionExpression(arrow)) => {
                        export.tags.insert("arrow");
                        export.callable = true;
                        export.returns = returns(&arrow.return_type);
                    }
                    Some(Expression::FunctionExpression(function)) => {
                        export.callable = true;
                        export.returns = returns(&function.return_type);
                    }
                    Some(init) if imported_root(init) => export.forward = Some("alias"),
                    _ => {}
                }
                exports.push(export);
            }
            exports
        }
        Declaration::FunctionDeclaration(function) => {
            let wrapper = (function.body.as_ref())
                .is_some_and(|body| wraps(&function.params, body, imported))
                .then_some("wrapper");
            (function.id.iter())
                .map(|id| Export {
                    callable: true,
                    returns: returns(&function.return_type),
                    ..export(&id.name, "function", Vec::new(), wrapper)
                })
                .collect()
        }
        Declaration::ClassDeclaration(class) => class_export(class, text).into_iter().collect(),
        Declaration::TSTypeAliasDeclaration(alias) => {
            let forward = matches!(&alias.type_annotation, TSType::TSTypeReference(reference)
                if reference.type_arguments.is_none()
                    && matches!(&reference.type_name, TSTypeName::IdentifierReference(name)
                        if imported.contains(name.name.as_str())))
            .then_some("alias");
            vec![export(&alias.id.name, "type", Vec::new(), forward)]
        }
        Declaration::TSInterfaceDeclaration(interface) => {
            vec![export(&interface.id.name, "interface", Vec::new(), None)]
        }
        Declaration::TSEnumDeclaration(declaration) => {
            vec![export(&declaration.id.name, "enum", Vec::new(), None)]
        }
        _ => Vec::new(),
    }
}

fn class_export(class: &Class, text: &dyn Fn(oxc_span::Span) -> String) -> Option<Export> {
    let id = class.id.as_ref()?;
    Some(Export {
        name: id.name.to_string(),
        tags: BTreeSet::from(["class"]),
        annotations: class.implements.iter().map(|i| text(i.span)).collect(),
        forward: None,
        callable: false,
        returns: None,
    })
}

/// Whether a function only calls an imported one with its own parameters, in order:
/// `function f(a, b) { return g(a, b); }`.
fn wraps(params: &FormalParameters, body: &FunctionBody, imported: &BTreeSet<&str>) -> bool {
    match body.statements.as_slice() {
        [Statement::ReturnStatement(statement)] => (statement.argument.as_ref())
            .is_some_and(|argument| calls_with(params, argument, imported)),
        _ => false,
    }
}

fn calls_with(params: &FormalParameters, call: &Expression, imported: &BTreeSet<&str>) -> bool {
    let Expression::CallExpression(call) = call.without_parentheses() else {
        return false;
    };
    if !matches!(&call.callee, Expression::Identifier(callee) if imported.contains(callee.name.as_str()))
    {
        return false;
    }
    let names: Vec<Option<&str>> = (params.items.iter())
        .map(|param| match &param.pattern {
            BindingPattern::BindingIdentifier(ident) => Some(ident.name.as_str()),
            _ => None,
        })
        .collect();
    params.rest.is_none()
        && names.len() == call.arguments.len()
        && names.iter().zip(&call.arguments).all(|(name, argument)| {
            matches!(argument.as_expression(), Some(Expression::Identifier(ident))
                if Some(ident.name.as_str()) == *name)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(source: &str) -> Facts {
        analyze(source, Path::new("a.tsx")).unwrap()
    }

    fn export<'a>(facts: &'a Facts, name: &str) -> &'a Export {
        facts.exports.iter().find(|e| e.name == name).unwrap()
    }

    fn tags(facts: &Facts, name: &str) -> Vec<&'static str> {
        export(facts, name).tags.iter().copied().collect()
    }

    #[test]
    fn each_named_export_is_tagged_by_what_declares_it() {
        let facts = facts(
            "export function f() {}\nexport async function* g() {}\n\
             export const a = () => 1, b = 1, c = function () {};\nexport let l; export var v;\n\
             export class K {}\nexport type T = { a: 1 };\nexport interface I {}\nexport enum E { A }\n\
             const local = () => 2; export { local as renamed };\nexport default function d() {}\n\
             export const { x } = {};\nexport declare namespace N {}\nexport default class {}",
        );
        assert_eq!(tags(&facts, "f"), ["function"]);
        assert_eq!(tags(&facts, "g"), ["function"]);
        assert_eq!(tags(&facts, "a"), ["arrow", "const"]);
        assert_eq!(tags(&facts, "b"), ["const"]);
        assert_eq!(tags(&facts, "c"), ["const"]);
        assert_eq!(tags(&facts, "l"), ["let"]);
        assert_eq!(tags(&facts, "v"), ["var"]);
        assert_eq!(tags(&facts, "K"), ["class"]);
        assert_eq!(tags(&facts, "T"), ["type"]);
        assert_eq!(tags(&facts, "I"), ["interface"]);
        assert_eq!(tags(&facts, "E"), ["enum"]);
        assert_eq!(tags(&facts, "renamed"), ["arrow", "const"]);
        let names: Vec<&str> = facts.exports.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "f", "g", "a", "b", "c", "l", "v", "K", "T", "I", "E", "renamed"
            ]
        );
    }

    #[test]
    fn annotations_are_read_without_whitespace() {
        let facts = facts(
            "export const TOOL: Tool<\n  A,\n  B\n> = {};\nexport class S implements A, B<C> {}\n\
             export const bare = {};\nexport function f(): R { return 1 as R; }",
        );
        assert_eq!(export(&facts, "TOOL").annotations, ["Tool<A,B>"]);
        assert_eq!(export(&facts, "S").annotations, ["A", "B<C>"]);
        assert!(export(&facts, "bare").annotations.is_empty());
        assert!(export(&facts, "f").annotations.is_empty());
    }

    #[test]
    fn a_forward_is_a_reexport_an_alias_or_a_wrapper() {
        let facts = facts(
            "import { shared, other } from './shared';\nimport type { Shape } from './shape';\n\
             export { a } from './a';\nexport type { T } from './t';\nexport { type U } from './u';\n\
             export * from './all';\nexport * as ns from './ns';\nexport { shared };\n\
             export const alias = other;\nexport const member = other.member;\n\
             export type Same = Shape;\nexport type Generic = Shape<1>;\n\
             export function wrap(a, b) { return other(a, b); }\n\
             export const arrow = (a) => other(a);\nexport const block = (a) => { return (other(a)); };\n\
             export const expression = function (a) { return other(a); };\n\
             export function reorder(a, b) { return other(b, a); }\n\
             export function rest(...a) { return other(...a); }\nexport function nested({ a }) { return other(a); }\n\
             export function more(a) { other(a); return 1; }\nexport function bare() { return; }\n\
             export function value() { return 1; }\nexport const statement = (a) => { other(a); };\n\
             export const lambda = (a) => a;\nexport const fn = function () { if (1) {} };\n\
             function own() {}\nexport { own };\nexport { unknown };\nexport declare function d(a): void;\n\
             export function local(a) { return own(a); }\nexport const localAlias = own;\n\
             type Local = 1;\nexport type LocalType = Local;\nexport function method(a) { return other.m(a); }",
        );
        let forward = |name: &str| export(&facts, name).forward;
        for name in ["a", "*", "ns", "shared"] {
            assert_eq!(forward(name), Some("reexport"), "{name}");
        }
        assert_eq!(tags(&facts, "T"), ["type"]);
        assert_eq!(tags(&facts, "U"), ["type"]);
        assert_eq!(tags(&facts, "a"), ["reexport"]);
        for name in ["alias", "member", "Same"] {
            assert_eq!(forward(name), Some("alias"), "{name}");
        }
        // Only a function declaration wraps, and only a call of an imported name: an arrow or a
        // function expression is a value of its own, and a local callee adds the local code.
        assert_eq!(forward("wrap"), Some("wrapper"));
        for name in [
            "arrow",
            "block",
            "expression",
            "local",
            "localAlias",
            "LocalType",
            "method",
            "Generic",
            "reorder",
            "rest",
            "nested",
            "more",
            "bare",
            "value",
            "statement",
            "lambda",
            "fn",
            "own",
            "unknown",
            "d",
        ] {
            assert_eq!(forward(name), None, "{name}");
        }
        assert_eq!(facts.imports["Shape"], "./shape");
    }

    #[test]
    fn imports_calls_reads_and_renders_are_recorded_at_their_first_line() {
        let facts = facts(
            "import def, { a as b } from 'x';\nimport * as ns from './ns';\nimport './side';\n\
             b();\nns.run.now(); new ns.Client();\nconst h = process.env.HOME;\n\
             fn()(); obj[key](); obj[key].x;\nconst el = <div><Card.Body /><Card /><svg:path /></div>;\nb();",
        );
        assert_eq!(
            facts.imports,
            BTreeMap::from([
                ("b".to_string(), "x".to_string()),
                ("def".to_string(), "x".to_string()),
                ("ns".to_string(), "./ns".to_string()),
            ])
        );
        let keys = |map: &BTreeMap<String, u32>| {
            map.iter()
                .map(|(k, v)| format!("{k}:{v}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            keys(&facts.calls),
            ["b:4", "fn:7", "new ns.Client:5", "ns.run.now:5"]
        );
        assert_eq!(
            keys(&facts.reads),
            [
                "ns.Client:5",
                "ns.run:5",
                "ns.run.now:5",
                "process.env:6",
                "process.env.HOME:6"
            ]
        );
        assert_eq!(
            keys(&facts.renders),
            ["Card:8", "Card.Body:8", "div:8", "svg:path:8"]
        );
    }

    #[test]
    fn a_file_of_types_only_and_a_file_of_tests() {
        assert!(facts("export type A = 1;\nexport interface B {}").type_only());
        assert!(!facts("export type A = 1;\nexport enum E { A }").type_only());
        assert!(!facts("const a = 1;").type_only());
        assert!(facts("describe('x', () => { it('y', () => {}); });").tests());
        assert!(facts("test.each([1])('z', () => {});").tests());
        assert!(!facts("describe('x', () => {});").tests());
    }

    #[test]
    fn a_source_that_does_not_parse_is_an_error() {
        assert!(analyze("export const = ;", Path::new("a.ts")).is_err());
    }
}

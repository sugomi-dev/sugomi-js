//! How many ways a source runs: 1 and a branch for each `if`, loop, `case`, `catch`, ternary and
//! `&&`, `||` or `??`, as cyclomatic complexity counts them.

use oxc_ast::AstKind;
use oxc_semantic::Semantic;

/// The complexity of the program of `semantic`: 1 and its branches.
pub fn complexity(semantic: &Semantic) -> usize {
    let branches = (semantic.nodes().iter())
        .filter(|node| match node.kind() {
            AstKind::IfStatement(_)
            | AstKind::ForStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::WhileStatement(_)
            | AstKind::DoWhileStatement(_)
            | AstKind::CatchClause(_)
            | AstKind::ConditionalExpression(_)
            | AstKind::LogicalExpression(_) => true,
            AstKind::SwitchCase(case) => case.test.is_some(),
            _ => false,
        })
        .count();
    1 + branches
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn of(source: &str) -> usize {
        crate::parse::parse(source, Path::new("a.ts"), |_, semantic| {
            super::complexity(semantic)
        })
        .unwrap()
    }

    #[test]
    fn a_source_without_branches_runs_one_way() {
        assert_eq!(of("export const a = 1;\nfunction f() { return a; }"), 1);
    }

    #[test]
    fn each_branch_is_one_more_way() {
        let source = "if (a) {} else if (b) {} else {}\n\
                      for (;;) {} for (const x in o) {} for (const x of o) {} while (a) {} do {} while (a);\n\
                      switch (a) { case 1: break; case 2: break; default: }\n\
                      try {} catch {}\n\
                      const c = a ? b : d;\nconst e = (a && b) || c;\nconst g = c ?? d;";
        // if, else if, 5 loops, 2 cases (default is none), catch, ternary, &&, ||, ??
        assert_eq!(of(source), 1 + 2 + 5 + 2 + 1 + 1 + 3);
    }
}

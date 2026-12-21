//! brushy-brushy: a Meow Meow Script linter.
//!
//! Its first rule is the one meowbyte needs (docs/task/meowbyte.md, "Required
//! type annotations"): named functions annotate their parameters and, when
//! they return a value, their return type; exported `let`s annotate their
//! type. Anonymous functions (event callbacks) are exempt until event types
//! exist.
//!
//! Scripts written before the rule are listed in an allowlist
//! (`brushy-untyped.txt`). A listed file may break the rule; a file that is
//! not listed may not. The list only shrinks: a listed file that now passes,
//! or no longer exists, is an error until its line is removed.
//!
//! Linting takes a parse function, so a host can parse scripts with its own
//! vocabulary (which names are components, namespaces and static APIs) as
//! its runtime does: Mittens runs this with its registries
//! (`cargo run --example brushy`, `cargo test --test brushy`).
//! [`parse_open`] is the fallback for hosts without one.
pub mod cli;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use meow_meow_script::ast::{BlockStatement, ElseBranch, Expression, IfStatement, Statement};
use meow_meow_script::{MeowMeowParser, MeowMeowTokenizer};

/// The allowlist's file name at the workspace root (`allowlist --write`
/// writes it there).
pub const ALLOWLIST: &str = "brushy-untyped.txt";

/// The workspace's allowlist, compiled in: `check` uses it unless
/// `--allowlist` names another. Rebuilding picks up edits to the file.
pub const BUILT_IN_ALLOWLIST: &str = include_str!("../../../brushy-untyped.txt");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// 1-based line of the statement that contains the problem.
    pub line: usize,
    /// The enclosing named functions, outermost first.
    pub function: String,
    pub message: String,
}

/// Parses a script into a block with statement spans; `Err` is the message.
pub type Parse<'a> = &'a dyn Fn(&str) -> Result<BlockStatement, String>;

/// Parse with no host vocabulary: any uppercase name is a component, as in
/// the standard runtime. A host's namespaces and static APIs
/// (`GraphicsSettings.bloom.toggle(false)`) don't parse this way; hosts
/// that have them pass their own [`Parse`].
pub fn parse_open(source: &str) -> Result<BlockStatement, String> {
    let tokens = MeowMeowTokenizer::new(source)
        .tokenize()
        .map_err(|error| format!("tokenize: {}", error.message))?;
    MeowMeowParser::with_open_component_names_namespaces_and_static_apis(
        tokens,
        Vec::<String>::new(),
        Vec::<String>::new(),
        Vec::<String>::new(),
    )
    .parse_program_block()
    .map_err(|error| {
        let line = source[..error.span.start.min(source.len())].matches('\n').count() + 1;
        format!("parse error on line {line}: {}", error.message)
    })
}

/// Lint one parsed script; `source` gives the findings their lines.
pub fn lint_program(source: &str, program: &BlockStatement) -> Vec<Finding> {
    let mut lint = Lint { source, findings: Vec::new(), path: Vec::new() };
    lint.block(program, 1);
    lint.findings
}

/// Lint one script parsed with [`parse_open`]. `Err` is a parse error.
pub fn lint_source(source: &str) -> Result<Vec<Finding>, String> {
    Ok(lint_program(source, &parse_open(source)?))
}

struct Lint<'s> {
    source: &'s str,
    findings: Vec<Finding>,
    path: Vec<String>,
}

impl Lint<'_> {
    fn report(&mut self, line: usize, message: String) {
        let function = if self.path.is_empty() { "<module>".into() } else { self.path.join(" > ") };
        self.findings.push(Finding { line, function, message });
    }

    /// `fallback_line` is used for statements without a span (code-built
    /// blocks).
    fn block(&mut self, block: &BlockStatement, fallback_line: usize) {
        for (index, statement) in block.statements.iter().enumerate() {
            let line = block
                .span_of(index)
                .map_or(fallback_line, |span| span.line_column(self.source).0);
            self.statement(statement, line);
        }
    }

    fn statement(&mut self, statement: &Statement, line: usize) {
        match statement {
            Statement::Assignment(assignment) => match &assignment.value {
                Expression::Function { params, body, annotations } => {
                    let name = &assignment.name.0;
                    for (index, param) in params.iter().enumerate() {
                        let typed = annotations
                            .as_ref()
                            .and_then(|annotations| annotations.params.get(index))
                            .is_some_and(Option::is_some);
                        if !typed {
                            self.report(line, format!("fn {name}: parameter `{}` needs a type (`{}: Type`)", param.0, param.0));
                        }
                    }
                    let returns_value = returns_value(body);
                    let has_return_type = annotations.as_ref().is_some_and(|a| a.returns.is_some());
                    if returns_value && !has_return_type {
                        self.report(line, format!("fn {name}: returns a value, so it needs a return type (`fn {name}(...) -> Type`)"));
                    }
                    self.path.push(name.clone());
                    self.block(body, line);
                    self.path.pop();
                }
                value => {
                    if assignment.exported && assignment.ty.is_none() {
                        let name = &assignment.name.0;
                        self.report(line, format!("export let {name}: exported bindings need a type (`export let {name}: Type = ...`)"));
                    }
                    self.expression(value, line);
                }
            },
            Statement::Reassign { target, value } => {
                self.expression(target, line);
                self.expression(value, line);
            }
            Statement::Return(ret) => {
                if let Some(value) = &ret.value {
                    self.expression(value, line);
                }
            }
            Statement::If(statement) => self.if_statement(statement, line),
            Statement::Block(block) => self.block(block, line),
            Statement::Expression(expression) => self.expression(expression, line),
            Statement::ForIn { iterable, body, .. } => {
                self.expression(iterable, line);
                self.block(body, line);
            }
            Statement::While { condition, body } => {
                self.expression(condition, line);
                self.block(body, line);
            }
            Statement::Break | Statement::Continue | Statement::Import { .. } | Statement::TypeDecl { .. } => {}
        }
    }

    fn if_statement(&mut self, statement: &IfStatement, line: usize) {
        self.expression(&statement.condition, line);
        self.block(&statement.then_branch, line);
        match &statement.else_branch {
            Some(ElseBranch::Block(block)) => self.block(block, line),
            Some(ElseBranch::If(nested)) => self.if_statement(nested, line),
            None => {}
        }
    }

    /// Named functions inside expressions (in component bodies, tables and
    /// callbacks) are still checked; anonymous ones are not.
    fn expression(&mut self, expression: &Expression, line: usize) {
        match expression {
            Expression::Array(items) => items.iter().for_each(|item| self.expression(item, line)),
            Expression::Table(fields) => fields.iter().for_each(|field| self.expression(&field.value, line)),
            Expression::Index { base, index } => {
                self.expression(base, line);
                self.expression(index, line);
            }
            Expression::Call(call) => {
                self.expression(&call.callee, line);
                call.args.iter().for_each(|arg| self.expression(arg, line));
            }
            Expression::Component(component) => {
                for constructor in &component.constructors {
                    constructor.args.iter().for_each(|arg| self.expression(arg, line));
                }
                self.block(&component.body, line);
            }
            Expression::BinaryOp { lhs, rhs, .. } => {
                self.expression(lhs, line);
                self.expression(rhs, line);
            }
            Expression::UnaryOp { operand, .. } => self.expression(operand, line),
            Expression::Function { body, .. } => {
                self.path.push("fn".into());
                self.block(body, line);
                self.path.pop();
            }
            Expression::String(_)
            | Expression::Number(_)
            | Expression::Dimension(..)
            | Expression::Bool(_)
            | Expression::Null
            | Expression::Identifier(_)
            | Expression::Type(_) => {}
        }
    }
}

/// Whether the function's own body (not nested functions) has `return expr`.
fn returns_value(body: &BlockStatement) -> bool {
    fn block(block: &BlockStatement) -> bool {
        block.statements.iter().any(statement)
    }
    fn if_statement(statement: &IfStatement) -> bool {
        block(&statement.then_branch)
            || match &statement.else_branch {
                Some(ElseBranch::Block(branch)) => block(branch),
                Some(ElseBranch::If(nested)) => if_statement(nested),
                None => false,
            }
    }
    fn statement(statement: &Statement) -> bool {
        match statement {
            Statement::Return(ret) => ret.value.is_some(),
            Statement::If(statement) => if_statement(statement),
            Statement::Block(body)
            | Statement::ForIn { body, .. }
            | Statement::While { body, .. } => block(body),
            _ => false,
        }
    }
    block(body)
}

/// Every `.mms` file under `root`, relative to `root`, sorted. Skips build
/// output (`target`, `node_modules`), hidden directories (`.git`, `.games`),
/// personal `local` folders and the engine's `benchmarks` output, which are
/// gitignored, so a fresh clone checks the same files as a working copy.
pub fn scripts(root: &Path) -> Vec<PathBuf> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let skip = path.file_name().and_then(|name| name.to_str()).is_some_and(|name| {
                    name.starts_with('.') || matches!(name, "target" | "node_modules" | "local" | "benchmarks")
                });
                if !skip {
                    walk(root, &path, out);
                }
            } else if path.extension().is_some_and(|ext| ext == "mms") {
                out.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// The allowlist's paths (one per line, `#` starts a comment).
pub fn parse_allowlist(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// What `check` found, per category.
#[derive(Debug, Default)]
pub struct Report {
    /// Files not on the allowlist that break the rule, with their findings.
    pub violations: BTreeMap<String, Vec<Finding>>,
    /// Files not on the allowlist that don't parse.
    pub unparsed: BTreeMap<String, String>,
    /// Allowlisted files that now pass: remove them from the list.
    pub now_clean: Vec<String>,
    /// Allowlisted files that no longer exist.
    pub missing: Vec<String>,
    pub checked: usize,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        self.violations.is_empty() && self.unparsed.is_empty() && self.now_clean.is_empty() && self.missing.is_empty()
    }
}

/// Lint `files` (relative to `root`), parsed with `parse`, against
/// `allowlist`.
pub fn check(root: &Path, files: &[PathBuf], allowlist: &BTreeSet<String>, parse: Parse<'_>) -> Report {
    let mut report = Report { checked: files.len(), ..Report::default() };
    let mut seen = BTreeSet::new();
    for file in files {
        let key = file.to_string_lossy().replace('\\', "/");
        seen.insert(key.clone());
        let source = match std::fs::read_to_string(root.join(file)) {
            Ok(source) => source,
            Err(error) => {
                report.unparsed.insert(key, format!("cannot read: {error}"));
                continue;
            }
        };
        let listed = allowlist.contains(&key);
        match parse(&source).map(|program| lint_program(&source, &program)) {
            Ok(findings) if findings.is_empty() => {
                if listed {
                    report.now_clean.push(key);
                }
            }
            Ok(findings) => {
                if !listed {
                    report.violations.insert(key, findings);
                }
            }
            Err(error) => {
                if !listed {
                    report.unparsed.insert(key, error);
                }
            }
        }
    }
    report.missing = allowlist.iter().filter(|entry| !seen.contains(*entry)).cloned().collect();
    report
}

/// The allowlist that exempts exactly the files that fail today.
pub fn generate_allowlist(root: &Path, files: &[PathBuf], parse: Parse<'_>) -> String {
    let report = check(root, files, &BTreeSet::new(), parse);
    let mut entries: Vec<&String> = report.violations.keys().chain(report.unparsed.keys()).collect();
    entries.sort();
    let mut text = String::from(
        "# Scripts written before brushy-brushy's type-annotation rule.\n\
         # They may omit annotations; every other script may not. Remove a line\n\
         # when its file is annotated (brushy-brushy check says which); never add one.\n",
    );
    for entry in entries {
        text.push_str(entry);
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn messages(source: &str) -> Vec<String> {
        lint_source(source).unwrap().into_iter().map(|finding| finding.message).collect()
    }

    #[test]
    fn annotated_named_functions_and_exports_pass() {
        assert!(messages(
            "export let speed: f32 = 2.0\nfn scale(v: vec3, by: f32) -> vec3 { return v }\nfn log(msg: str) { print(msg) }"
        )
        .is_empty());
    }

    #[test]
    fn unannotated_parameters_returns_and_exports_are_reported() {
        let found = messages("export let speed = 2.0\nfn scale(v, by: f32) { return v }");
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].contains("export let speed"));
        assert!(found[1].contains("parameter `v`"));
        assert!(found[2].contains("return type"));
    }

    #[test]
    fn anonymous_callbacks_are_exempt_but_named_functions_inside_them_are_not() {
        let found = lint_source("on(btn, \"Click\", fn(event) {\n fn helper(x) { print(x) }\n helper(event)\n})").unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.contains("parameter `x`"));
        assert_eq!(found[0].function, "fn");
    }

    #[test]
    fn findings_carry_the_statement_line_and_function_path() {
        let found = lint_source("let a = 1\n\nfn outer(x: f32) {\n  fn inner(y) { print(y) }\n}").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 4);
        assert_eq!(found[0].function, "outer");
    }

    #[test]
    fn a_return_inside_a_nested_function_does_not_count() {
        assert!(messages("fn f(x: f32) { on(x, \"E\", fn() { return 1 }) }").is_empty());
    }

    #[test]
    fn type_declarations_are_not_findings() {
        assert!(messages("type Options = {\n  width: f32\n  label?: str\n}\nfn panel(options: Options) { print(options) }").is_empty());
    }

    #[test]
    fn hidden_local_and_benchmark_folders_are_not_scripts() {
        let root = std::env::temp_dir().join(format!("brushy-skip-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["examples", "examples/local", ".games/x", "benchmarks"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("a.mms"), "fn f(x) { }").unwrap();
        }
        assert_eq!(scripts(&root), [PathBuf::from("examples/a.mms")]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_allowlist_exempts_files_and_only_shrinks() {
        let root = std::env::temp_dir().join(format!("brushy-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("examples")).unwrap();
        std::fs::write(root.join("examples/old.mms"), "fn f(x) { return x }").unwrap();
        std::fs::write(root.join("examples/new.mms"), "fn g(x) { return x }").unwrap();
        std::fs::write(root.join("examples/clean.mms"), "fn h(x: f32) -> f32 { return x }").unwrap();
        let files = scripts(&root);
        assert_eq!(files.len(), 3);

        let allowlist = parse_allowlist("# header\nexamples/old.mms\nexamples/clean.mms\nexamples/gone.mms\n");
        let report = check(&root, &files, &allowlist, &parse_open);
        assert_eq!(report.violations.keys().collect::<Vec<_>>(), ["examples/new.mms"]);
        assert_eq!(report.now_clean, ["examples/clean.mms"]);
        assert_eq!(report.missing, ["examples/gone.mms"]);
        assert!(!report.is_ok());

        let generated = parse_allowlist(&generate_allowlist(&root, &files, &parse_open));
        assert_eq!(generated, BTreeSet::from(["examples/new.mms".to_string(), "examples/old.mms".to_string()]));
        assert!(check(&root, &files, &generated, &parse_open).is_ok());
        std::fs::remove_dir_all(&root).unwrap();
    }
}

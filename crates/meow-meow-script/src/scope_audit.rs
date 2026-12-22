//! Static audit for the closure semantics change in `docs/task/meowbyte.md`:
//! closures capturing variables by reference with hoisted, lexical scopes,
//! instead of a per-call copy of a definition-time snapshot with a fallback
//! to the caller's scopes.
//!
//! It reports, per parsed program:
//! - [`FindingKind::LostWrite`]: a function assigns a variable declared
//!   outside it. Today the write lands in the call's copy and is dropped; with
//!   cells it persists.
//! - [`FindingKind::StaleRead`]: a function reads an outer variable that its
//!   declaring scope reassigns after the function is created, or in a loop
//!   around it. Today the function sees the old value; with cells, the new one.
//! - [`FindingKind::DynamicLookup`]: a function uses a name no enclosing
//!   scope declares, even hoisted, and the runtime does not provide. Today
//!   only the caller's scopes can supply it.
//!
//! Declarations count for their whole function (hoisted, function-wide), so
//! the audit errs toward fewer dynamic lookups and more stale reads. Inside a
//! component body, unresolved calls are builder calls, and `name`, `id`,
//! `guid`, `class` and unresolved names are property assignments, as the
//! evaluator treats them. The call on the right of `->` is a method of the
//! query result, like the right of `.`.
use crate::ast::{BinOpKind, BlockStatement, ElseBranch, Expression, IfStatement, ImportItem, Statement};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FindingKind {
    LostWrite,
    StaleRead,
    DynamicLookup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub kind: FindingKind,
    /// The variable or name.
    pub name: String,
    /// The function where it happens, outermost first (`"<module>"`, named
    /// functions by name, anonymous ones as `fn#n`).
    pub function: Vec<String>,
    /// Where the variable is declared, for writes and stale reads.
    pub declared_in: Option<Vec<String>>,
}

struct Frame {
    parent: Option<usize>,
    name: String,
    declared: HashSet<String>,
    /// Sequence number and enclosing loops (in the parent) of the definition.
    def_seq: usize,
    def_loops: Vec<usize>,
}

enum Event {
    Read { frame: usize, name: String, builder_call: bool },
    Write { frame: usize, name: String, seq: usize, loops: Vec<usize>, in_body: bool },
}

#[derive(Default)]
struct Walker {
    frames: Vec<Frame>,
    events: Vec<Event>,
    seq: usize,
    next_loop: usize,
}

struct Context {
    frame: usize,
    loops: Vec<usize>,
    /// Inside a component body (reset at function boundaries).
    in_body: bool,
}

/// Audits one program; `provided(name)` is true for runtime-provided names.
pub fn audit(statements: &[Statement], provided: impl Fn(&str) -> bool) -> Vec<Finding> {
    let mut walker = Walker::default();
    walker.frames.push(Frame {
        parent: None,
        name: "<module>".into(),
        declared: HashSet::new(),
        def_seq: 0,
        def_loops: Vec::new(),
    });
    let mut context = Context { frame: 0, loops: Vec::new(), in_body: false };
    for statement in statements {
        walker.statement(statement, &mut context);
    }
    walker.findings(&provided)
}

impl Walker {
    fn tick(&mut self) -> usize {
        self.seq += 1;
        self.seq
    }

    fn declare(&mut self, frame: usize, name: &str) {
        self.frames[frame].declared.insert(name.to_string());
    }

    fn block(&mut self, block: &BlockStatement, context: &mut Context) {
        for statement in &block.statements {
            self.statement(statement, context);
        }
    }

    fn statement(&mut self, statement: &Statement, context: &mut Context) {
        match statement {
            Statement::Assignment(assignment) => {
                self.declare(context.frame, &assignment.name.0);
                match &assignment.value {
                    Expression::Function { params, body, .. } => {
                        self.function(Some(&assignment.name.0), params, body, context)
                    }
                    value => self.expression(value, context),
                }
            }
            Statement::Reassign { target, value } => {
                self.expression(value, context);
                match target {
                    // Always a component property inside a component body.
                    Expression::Identifier(name)
                        if context.in_body && matches!(name.0.as_str(), "name" | "id" | "guid" | "class") => {}
                    Expression::Identifier(name) => {
                        let seq = self.tick();
                        self.events.push(Event::Write {
                            frame: context.frame,
                            name: name.0.clone(),
                            seq,
                            loops: context.loops.clone(),
                            in_body: context.in_body,
                        });
                    }
                    // Field and index writes go through a shared table.
                    other => self.expression(other, context),
                }
            }
            Statement::Return(value) => {
                if let Some(value) = &value.value {
                    self.expression(value, context);
                }
            }
            Statement::If(statement) => self.if_statement(statement, context),
            Statement::Block(block) => self.block(block, context),
            Statement::Expression(expression) => self.expression(expression, context),
            Statement::ForIn { binding, iterable, body } => {
                self.expression(iterable, context);
                self.declare(context.frame, &binding.0);
                self.looped(body, context);
            }
            Statement::While { condition, body } => {
                self.expression(condition, context);
                self.looped(body, context);
            }
            Statement::Break | Statement::Continue => {}
            Statement::Import { items, .. } => {
                for item in items {
                    let name = match item {
                        ImportItem::Named(name) => name,
                        ImportItem::NamedAlias { alias, .. }
                        | ImportItem::PositionalAlias { alias, .. } => alias,
                    };
                    self.declare(context.frame, &name.0);
                }
            }
            Statement::TypeDecl { .. } => {}
        }
    }

    fn looped(&mut self, body: &BlockStatement, context: &mut Context) {
        self.next_loop += 1;
        context.loops.push(self.next_loop);
        self.block(body, context);
        context.loops.pop();
    }

    fn if_statement(&mut self, statement: &IfStatement, context: &mut Context) {
        self.expression(&statement.condition, context);
        self.block(&statement.then_branch, context);
        match &statement.else_branch {
            Some(ElseBranch::Block(block)) => self.block(block, context),
            Some(ElseBranch::If(nested)) => self.if_statement(nested, context),
            None => {}
        }
    }

    fn function(
        &mut self,
        name: Option<&str>,
        params: &[crate::ast::Ident],
        body: &BlockStatement,
        context: &Context,
    ) {
        let def_seq = self.tick();
        let index = self.frames.len();
        let name = name.map_or_else(|| format!("fn#{index}"), str::to_string);
        self.frames.push(Frame {
            parent: Some(context.frame),
            name,
            declared: params.iter().map(|param| param.0.clone()).collect(),
            def_seq,
            def_loops: context.loops.clone(),
        });
        let mut inner = Context { frame: index, loops: Vec::new(), in_body: false };
        self.block(body, &mut inner);
    }

    fn read(&mut self, name: &str, builder_call: bool, context: &Context) {
        self.events.push(Event::Read {
            frame: context.frame,
            name: name.to_string(),
            builder_call: builder_call && context.in_body,
        });
    }

    fn expression(&mut self, expression: &Expression, context: &mut Context) {
        match expression {
            Expression::String(_)
            | Expression::Number(_)
            | Expression::Dimension(..)
            | Expression::Bool(_)
            | Expression::Null
            | Expression::Type(_) => {}
            Expression::Identifier(name) => self.read(&name.0, false, context),
            Expression::Array(items) => {
                for item in items {
                    self.expression(item, context);
                }
            }
            Expression::Table(fields) => {
                for field in fields {
                    self.expression(&field.value, context);
                }
            }
            Expression::Index { base, index } => {
                self.expression(base, context);
                self.expression(index, context);
            }
            Expression::Call(call) => {
                match call.callee.as_ref() {
                    Expression::Identifier(name) => self.read(&name.0, true, context),
                    callee => self.expression(callee, context),
                }
                for arg in &call.args {
                    self.expression(arg, context);
                }
            }
            Expression::Component(component) => {
                for constructor in &component.constructors {
                    for arg in &constructor.args {
                        self.expression(arg, context);
                    }
                }
                let outer = context.in_body;
                context.in_body = true;
                self.block(&component.body, context);
                context.in_body = outer;
            }
            Expression::BinaryOp { op: BinOpKind::Dot, lhs, rhs } => {
                self.expression(lhs, context);
                // The right side names a field or method, not a variable.
                match rhs.as_ref() {
                    Expression::Identifier(_) => {}
                    Expression::Call(call) => {
                        for arg in &call.args {
                            self.expression(arg, context);
                        }
                    }
                    other => self.expression(other, context),
                }
            }
            Expression::BinaryOp { lhs, rhs, .. } => {
                self.expression(lhs, context);
                self.expression(rhs, context);
            }
            Expression::UnaryOp { operand, .. } => self.expression(operand, context),
            Expression::Function { params, body, .. } => self.function(None, params, body, context),
        }
    }

    /// The innermost frame, from `frame` outwards, that declares `name`.
    fn resolve(&self, frame: usize, name: &str) -> Option<usize> {
        let mut current = Some(frame);
        while let Some(index) = current {
            if self.frames[index].declared.contains(name) {
                return Some(index);
            }
            current = self.frames[index].parent;
        }
        None
    }

    fn path(&self, frame: usize) -> Vec<String> {
        let mut names = Vec::new();
        let mut current = Some(frame);
        while let Some(index) = current {
            names.push(self.frames[index].name.clone());
            current = self.frames[index].parent;
        }
        names.reverse();
        names
    }

    /// The frame on the chain from `frame` up whose parent is `ancestor`.
    fn child_of(&self, frame: usize, ancestor: usize) -> usize {
        let mut current = frame;
        while self.frames[current].parent != Some(ancestor) {
            current = self.frames[current].parent.expect("ancestor is on the chain");
        }
        current
    }

    fn findings(&self, provided: &impl Fn(&str) -> bool) -> Vec<Finding> {
        let mut seen = HashSet::new();
        let mut findings = Vec::new();
        let mut push = |finding: Finding| {
            let key = (finding.kind, finding.name.clone(), finding.function.clone());
            if seen.insert(key) {
                findings.push(finding);
            }
        };
        for event in &self.events {
            match event {
                Event::Write { frame, name, in_body, .. } => match self.resolve(*frame, name) {
                    Some(declared) if declared != *frame => push(Finding {
                        kind: FindingKind::LostWrite,
                        name: name.clone(),
                        function: self.path(*frame),
                        declared_in: Some(self.path(declared)),
                    }),
                    Some(_) => {}
                    // A field assignment in a component body, or an error today.
                    None if *in_body || *frame == 0 || provided(name) => {}
                    None => push(Finding {
                        kind: FindingKind::DynamicLookup,
                        name: name.clone(),
                        function: self.path(*frame),
                        declared_in: None,
                    }),
                },
                Event::Read { frame, name, builder_call } => match self.resolve(*frame, name) {
                    Some(declared) if declared != *frame => {
                        let closure = self.child_of(*frame, declared);
                        let created = &self.frames[closure];
                        let stale = self.events.iter().any(|other| match other {
                            Event::Write { frame: writer, name: written, seq, loops, .. } => {
                                *writer == declared
                                    && written == name
                                    && (*seq > created.def_seq
                                        || loops.iter().any(|id| created.def_loops.contains(id)))
                            }
                            Event::Read { .. } => false,
                        });
                        if stale {
                            push(Finding {
                                kind: FindingKind::StaleRead,
                                name: name.clone(),
                                function: self.path(*frame),
                                declared_in: Some(self.path(declared)),
                            });
                        }
                    }
                    Some(_) => {}
                    None if *builder_call || *frame == 0 || provided(name) => {}
                    None => push(Finding {
                        kind: FindingKind::DynamicLookup,
                        name: name.clone(),
                        function: self.path(*frame),
                        declared_in: None,
                    }),
                },
            }
        }
        findings.sort_by(|a, b| (a.kind, &a.function, &a.name).cmp(&(b.kind, &b.function, &b.name)));
        findings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MeowMeowParser, MeowMeowTokenizer};

    fn findings(source: &str) -> Vec<(FindingKind, String, String)> {
        let tokens = MeowMeowTokenizer::new(source).tokenize().unwrap();
        let program = MeowMeowParser::new(tokens).parse_program().unwrap();
        audit(&program, |name| matches!(name, "print" | "len" | "on" | "query"))
            .into_iter()
            .map(|finding| (finding.kind, finding.name, finding.function.join(" > ")))
            .collect()
    }

    #[test]
    fn writes_to_outer_variables_are_lost_writes_but_table_fields_are_not() {
        let found = findings(
            r#"
            let count = 0
            let state = { count = 0 }
            fn bump() {
                count = count + 1
                state.count = state.count + 1
                let local = 1
                local = 2
            }
            "#,
        );
        assert_eq!(found, [(FindingKind::LostWrite, "count".into(), "<module> > bump".into())]);
    }

    #[test]
    fn reads_of_variables_reassigned_after_creation_or_in_the_same_loop_are_stale() {
        let found = findings(
            r#"
            let early = 1
            early = 2
            let late = 1
            let label = ""
            fn show() {
                print(early)
                print(late)
            }
            late = 3
            for i in [1, 2] {
                label = "row " + i
                on(null, "Click", fn(event) {
                    print(label)
                    print(i)
                })
            }
            "#,
        );
        assert_eq!(
            found,
            [
                (FindingKind::StaleRead, "label".into(), "<module> > fn#2".into()),
                (FindingKind::StaleRead, "late".into(), "<module> > show".into()),
            ]
        );
    }

    #[test]
    fn later_helpers_resolve_when_hoisted_and_unknown_names_are_dynamic() {
        let found = findings(
            r##"
            fn first() { second() caller_only() }
            fn second() { print("ok") }
            T { label("builder") name = "field" }
            fn shield(name) {
                T { name = name + "_shell" }
                query("#target").set_text("query method")
            }
             "##,
        );
        assert_eq!(found, [(FindingKind::DynamicLookup, "caller_only".into(), "<module> > first".into())]);
    }
}

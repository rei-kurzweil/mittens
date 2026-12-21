//! Lexical scopes: hoisting, closures that capture by reference, and calls.
//!
//! Every variable lives in a [`Binding`] that closures share. A block's
//! `let`, `fn` and import names are declared when the block starts, and its
//! functions are created then, so code anywhere in the block (and closures
//! created early) sees every name it declares. A call runs in the closure's
//! own environment, never the caller's.
use super::*;

impl<H: Host> Evaluator<'_, H> {
    /// The innermost initialized variable called `name`. A variable whose
    /// `let` hasn't run yet is skipped, so an outer one of the same name is
    /// still visible until then.
    pub(super) fn lookup(&self, name: &str) -> Option<Value> {
        self.binding(name).and_then(Binding::get)
    }

    pub(super) fn binding(&self, name: &str) -> Option<&Binding> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).filter(|binding| binding.is_initialized()))
    }

    /// `let name = value` in the innermost scope. A hoisted declaration keeps
    /// its storage, so closures that captured it see the value.
    pub(super) fn define(&mut self, name: &str, value: Value) {
        let scope = self.scopes.last_mut().expect("evaluator has a scope");
        match scope.get(name) {
            Some(binding) => binding.set(value),
            None => {
                scope.insert(name.to_string(), Binding::new(value));
            }
        }
    }

    /// A new innermost scope with `bindings` as fresh variables.
    pub(super) fn push_scope(&mut self, bindings: impl IntoIterator<Item = (String, Value)>) {
        self.scopes.push(
            bindings
                .into_iter()
                .map(|(name, value)| (name, Binding::new(value)))
                .collect(),
        );
    }

    /// Hoisting for a block about to run in the innermost scope: declare its
    /// `let`, `fn` and import names, then create its functions.
    pub(super) fn hoist(&mut self, statements: &[Statement]) -> Result<(), EvalError> {
        let scope = self.scopes.last_mut().expect("evaluator has a scope");
        for statement in statements {
            for name in declared_names(statement) {
                scope.entry(name).or_insert_with(Binding::declared);
            }
        }
        for statement in statements {
            if let Statement::Assignment(assignment) = statement
                && matches!(assignment.value, Expression::Function { .. })
            {
                let function = self.eval_expr(&assignment.value)?;
                self.define(&assignment.name.0, function);
            }
        }
        Ok(())
    }

    /// The variables a closure over `body` captures: the storage of every
    /// outer name the body mentions, including declared-but-uninitialized
    /// ones so later `let`s are seen. Names nothing declares (builtins,
    /// component and namespace names) are left out.
    pub(super) fn capture(&self, params: &[String], body: &BlockStatement) -> CapturedEnv {
        let mut names = HashSet::new();
        block_names(body, &mut names);
        for param in params {
            names.remove(param);
        }
        let captured = names
            .into_iter()
            .filter_map(|name| {
                let binding = self.scopes.iter().rev().find_map(|scope| scope.get(&name))?;
                Some((name, binding.clone()))
            })
            .collect();
        Arc::new(captured)
    }

    /// Run `f` with `captured` and a scope of `params` bound to `args` as the
    /// whole environment, then restore the caller's scopes.
    pub(super) fn with_closure_env<R>(
        &mut self,
        captured: &CapturedEnv,
        params: Vec<String>,
        args: &[Value],
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let caller = std::mem::replace(&mut self.scopes, vec![(**captured).clone()]);
        self.push_scope(
            params
                .into_iter()
                .enumerate()
                .map(|(i, param)| (param, args.get(i).cloned().unwrap_or(Value::Null))),
        );
        let result = f(self);
        self.scopes = caller;
        result
    }
}

/// The names a statement declares in its block: `let`/`fn` and imports.
fn declared_names(statement: &Statement) -> Vec<String> {
    match statement {
        Statement::Assignment(assignment) => vec![assignment.name.0.clone()],
        Statement::Import { items, .. } => items
            .iter()
            .map(|item| match item {
                ImportItem::Named(name) => name.0.clone(),
                ImportItem::NamedAlias { alias, .. } | ImportItem::PositionalAlias { alias, .. } => {
                    alias.0.clone()
                }
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Every identifier mentioned in `block`, nested functions included. Field
/// names after `.` are included too; capturing a variable that happens to
/// share a field's name is harmless.
fn block_names(block: &BlockStatement, names: &mut HashSet<String>) {
    for statement in &block.statements {
        statement_names(statement, names);
    }
}

fn statement_names(statement: &Statement, names: &mut HashSet<String>) {
    match statement {
        Statement::Assignment(assignment) => expression_names(&assignment.value, names),
        Statement::Reassign { target, value } => {
            expression_names(target, names);
            expression_names(value, names);
        }
        Statement::Return(ret) => {
            if let Some(value) = &ret.value {
                expression_names(value, names);
            }
        }
        Statement::If(statement) => if_names(statement, names),
        Statement::Block(block) => block_names(block, names),
        Statement::Expression(expression) => expression_names(expression, names),
        Statement::ForIn { iterable, body, .. } => {
            expression_names(iterable, names);
            block_names(body, names);
        }
        Statement::While { condition, body } => {
            expression_names(condition, names);
            block_names(body, names);
        }
        Statement::Break | Statement::Continue | Statement::Import { .. } | Statement::TypeDecl { .. } => {}
    }
}

fn if_names(statement: &crate::ast::IfStatement, names: &mut HashSet<String>) {
    expression_names(&statement.condition, names);
    block_names(&statement.then_branch, names);
    match &statement.else_branch {
        Some(ElseBranch::Block(block)) => block_names(block, names),
        Some(ElseBranch::If(nested)) => if_names(nested, names),
        None => {}
    }
}

fn expression_names(expression: &Expression, names: &mut HashSet<String>) {
    match expression {
        Expression::Identifier(name) => {
            names.insert(name.0.clone());
        }
        Expression::Array(items) => {
            for item in items {
                expression_names(item, names);
            }
        }
        Expression::Table(fields) => {
            for field in fields {
                expression_names(&field.value, names);
            }
        }
        Expression::Index { base, index } => {
            expression_names(base, names);
            expression_names(index, names);
        }
        Expression::Call(call) => {
            expression_names(&call.callee, names);
            for arg in &call.args {
                expression_names(arg, names);
            }
        }
        Expression::Component(component) => {
            for constructor in &component.constructors {
                for arg in &constructor.args {
                    expression_names(arg, names);
                }
            }
            block_names(&component.body, names);
        }
        Expression::BinaryOp { lhs, rhs, .. } => {
            expression_names(lhs, names);
            expression_names(rhs, names);
        }
        Expression::UnaryOp { operand, .. } => expression_names(operand, names),
        Expression::Function { body, .. } => block_names(body, names),
        // Type names (`f32`, `vec3`) are bindings imported from "types".
        Expression::Type(ty) => type_names(ty, names),
        Expression::String(_)
        | Expression::Number(_)
        | Expression::Dimension(..)
        | Expression::Bool(_)
        | Expression::Null => {}
    }
}

fn type_names(ty: &crate::ast::TypeExpression, names: &mut HashSet<String>) {
    match ty {
        crate::ast::TypeExpression::Named { name, .. } => {
            names.insert(name.0.clone());
        }
        crate::ast::TypeExpression::Record { fields, .. } => {
            for field in fields {
                type_names(&field.ty, names);
            }
        }
    }
}

//! The resolver (meowbyte slice A): every name a program uses becomes a
//! register, an upvalue, a module slot, a builtin or a host name, decided
//! once before any code runs.
//!
//! Scoping matches the tree walker (`evaluator_scopes.rs`):
//! - a block's `let`, `fn` and import names are declared when the block
//!   starts (hoisting); `fn`s are usable from the start, a `let` from its
//!   statement on. Before its `let` runs, a name in the same function still
//!   refers to an outer variable of that name; a closure refers to the inner
//!   one (it captured the declared variable);
//! - a function sees only its own variables and the ones it captures, never
//!   its caller's;
//! - each `for`/`while` iteration has fresh variables;
//! - inside a component body, a call to a name nothing declares is a builder
//!   call, and assigning one (or `name`, `id`, `guid`, `class`) sets a
//!   property; the right side of `.` and `->` is a field or method name.
//!
//! Captured locals follow Lua: they stay in registers while their function
//! runs, and [`Close`] records where the compiler emits `CLOSE` to move them
//! to the heap (a block or loop iteration that declared one ending, or a
//! return from a function that has one).
//!
//! Traversal order, which [`Resolved::uses`] follows and the compiler must
//! too: at block entry the block's hoisted functions are resolved first (in
//! source order), then its statements in order; within a statement,
//! expressions left to right, a declaration's value before its name.
use std::collections::BTreeSet;
use std::fmt;

use crate::ast::{
    BinOpKind, BlockStatement, ElseBranch, Expression, Ident, IfStatement, ImportItem, Statement,
    TypeExpression,
};

/// Names the language provides itself (the tree walker's built-in calls).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Builtin {
    Print,
    Assert,
    Range,
    Len,
    ByteLen,
    IsString,
    Query,
    QueryAll,
    On,
    OnGlobal,
    World,
    Math,
}

impl Builtin {
    pub const ALL: &'static [Builtin] = &[
        Builtin::Print,
        Builtin::Assert,
        Builtin::Range,
        Builtin::Len,
        Builtin::ByteLen,
        Builtin::IsString,
        Builtin::Query,
        Builtin::QueryAll,
        Builtin::On,
        Builtin::OnGlobal,
        Builtin::World,
        Builtin::Math,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Builtin::Print => "print",
            Builtin::Assert => "assert",
            Builtin::Range => "range",
            Builtin::Len => "len",
            Builtin::ByteLen => "byte_len",
            Builtin::IsString => "is_string",
            Builtin::Query => "query",
            Builtin::QueryAll => "query_all",
            Builtin::On => "on",
            Builtin::OnGlobal => "on_global",
            Builtin::World => "world",
            Builtin::Math => "Math",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Builtin::ALL.iter().copied().find(|builtin| builtin.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// A register of the current function.
    Local(u8),
    /// An upvalue of the current closure.
    Upvalue(u8),
    /// A top-level variable of the module.
    Module(u16),
    Builtin(Builtin),
    /// A name the host provides (component types, namespaces, host APIs).
    Host,
    /// Inside a component body: a builder call to a name nothing declares.
    BuilderCall,
    /// Inside a component body: assigning a component property.
    Property,
    /// Nothing declares it. Today the tree walker evaluates it to a symbol
    /// (flag arguments); a typo looks the same.
    Unresolved,
}

/// Where a closure's upvalue comes from when the closure is created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpvalueDesc {
    pub name: String,
    /// `true`: register `index` of the enclosing function; `false`: upvalue
    /// `index` of the enclosing closure.
    pub from_parent_local: bool,
    pub index: u8,
}

/// One mention of a name, in traversal order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    /// The enclosing functions, outermost first (`<module>`, then named
    /// functions by name and anonymous ones as `fn#n`).
    pub function: String,
    pub name: String,
    pub resolution: Resolution,
    pub write: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAt {
    /// A plain block that declared a captured local ends.
    BlockExit,
    /// Each iteration of a loop whose variables include a captured local.
    LoopIteration,
    /// The function returns while it has captured locals.
    Return,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Close {
    pub function: String,
    /// Close every open upvalue at or above this register.
    pub from_register: u8,
    pub at: CloseAt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedFunction {
    pub name: String,
    pub params: Vec<String>,
    /// Registers its frame needs at most: locals, plus the compiler's
    /// temporaries when it drives resolution.
    pub locals: u8,
    pub upvalues: Vec<UpvalueDesc>,
    /// Registers some closure captures.
    pub captured: BTreeSet<u8>,
    /// Functions it creates, in traversal order.
    pub functions: Vec<ResolvedFunction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub module_slots: Vec<String>,
    pub main: ResolvedFunction,
    pub uses: Vec<Use>,
    pub closes: Vec<Close>,
}

impl Resolved {
    /// Names nothing declares, outside component-body builder calls and
    /// property assignments, each once.
    pub fn unresolved(&self) -> BTreeSet<&str> {
        self.uses
            .iter()
            .filter(|used| used.resolution == Resolution::Unresolved)
            .map(|used| used.name.as_str())
            .collect()
    }
}

impl fmt::Display for Resolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Resolution::Local(register) => write!(f, "r{register}"),
            Resolution::Upvalue(index) => write!(f, "u{index}"),
            Resolution::Module(slot) => write!(f, "m{slot}"),
            Resolution::Builtin(builtin) => write!(f, "builtin {}", builtin.name()),
            Resolution::Host => f.write_str("host"),
            Resolution::BuilderCall => f.write_str("builder call"),
            Resolution::Property => f.write_str("property"),
            Resolution::Unresolved => f.write_str("unresolved"),
        }
    }
}

impl fmt::Display for Resolved {
    /// One line per use and per close, for golden tests and debugging.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for used in &self.uses {
            let write = if used.write { " (write)" } else { "" };
            writeln!(f, "{}: {} -> {}{write}", used.function, used.name, used.resolution)?;
        }
        for close in &self.closes {
            writeln!(f, "{}: close r{}.. at {:?}", close.function, close.from_register, close.at)?;
        }
        Ok(())
    }
}

/// Resolve a module's top-level statements. `provided` names what the host
/// supplies (component types, namespaces, APIs).
pub fn resolve(statements: &[Statement], provided: impl Fn(&str) -> bool) -> Result<Resolved, String> {
    let mut resolver = Resolver::new(&provided);
    resolver.push_block(BlockKind::Module, statements)?;
    resolver.statements(statements)?;
    resolver.pop_block();
    let main = resolver.functions.pop().expect("module function").finish();
    Ok(Resolved {
        module_slots: resolver.module_slots,
        main,
        uses: resolver.uses,
        closes: resolver.closes,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockKind {
    Module,
    Plain,
    Loop,
    /// A component expression's body: declarations are locals, and unknown
    /// calls and assignments are builder calls and properties.
    Body,
}

struct Declared {
    name: String,
    /// Register, or module slot in the module block.
    home: u16,
    initialized: bool,
}

struct Block {
    kind: BlockKind,
    names: Vec<Declared>,
    /// The first register this block allocated.
    base: u8,
    captures: bool,
}

struct FunctionState {
    name: String,
    path: String,
    params: Vec<String>,
    blocks: Vec<Block>,
    next_register: u8,
    locals: u8,
    upvalues: Vec<UpvalueDesc>,
    captured: BTreeSet<u8>,
    functions: Vec<ResolvedFunction>,
}

impl FunctionState {
    fn new(name: String, params: Vec<String>, path: String) -> Self {
        Self {
            name,
            path,
            params,
            blocks: Vec::new(),
            next_register: 0,
            locals: 0,
            upvalues: Vec::new(),
            captured: BTreeSet::new(),
            functions: Vec::new(),
        }
    }

    fn in_body(&self) -> bool {
        self.blocks.iter().any(|block| block.kind == BlockKind::Body)
    }

    fn finish(self) -> ResolvedFunction {
        ResolvedFunction {
            name: self.name,
            params: self.params,
            locals: self.locals,
            upvalues: self.upvalues,
            captured: self.captured,
            functions: self.functions,
        }
    }
}

/// Scope bookkeeping shared by [`resolve`] and the compiler, which resolves
/// names as it emits code (as Lua's compiler does) through the
/// `pub(crate)` methods below.
pub(crate) struct Resolver<'p> {
    provided: &'p dyn Fn(&str) -> bool,
    functions: Vec<FunctionState>,
    module_slots: Vec<String>,
    uses: Vec<Use>,
    closes: Vec<Close>,
    anonymous: usize,
}

impl<'p> Resolver<'p> {
    pub(crate) fn new(provided: &'p dyn Fn(&str) -> bool) -> Self {
        Resolver {
            provided,
            functions: vec![FunctionState::new("<module>".into(), Vec::new(), "<module>".into())],
            module_slots: Vec::new(),
            uses: Vec::new(),
            closes: Vec::new(),
            anonymous: 0,
        }
    }

    /// End resolution: the module function (registers for top-level
    /// blocks' locals and temporaries) and the module slot names.
    pub(crate) fn finish_main(mut self) -> (ResolvedFunction, Vec<String>) {
        let main = self.functions.pop().expect("module function").finish();
        (main, self.module_slots)
    }

    pub(crate) fn module_slots(&self) -> &[String] {
        &self.module_slots
    }

    /// Declare a session's existing top-level names (from earlier
    /// evaluations) in the open module block, keeping their slots.
    pub(crate) fn seed_module(&mut self, names: &[String]) -> Result<(), String> {
        for name in names {
            self.declare(name, true)?;
        }
        Ok(())
    }

    fn current(&mut self) -> &mut FunctionState {
        self.functions.last_mut().expect("a function is open")
    }

    pub(crate) fn next_register(&self) -> u8 {
        self.functions.last().expect("a function is open").next_register
    }

    /// Free temporaries above `mark` (never below the open block's locals).
    pub(crate) fn set_next_register(&mut self, mark: u8) {
        self.current().next_register = mark;
    }

    pub(crate) fn allocate_register(&mut self) -> Result<u8, String> {
        let function = self.current();
        let register = function.next_register;
        function.next_register = register
            .checked_add(1)
            .ok_or_else(|| format!("{}: more than 255 locals", function.path))?;
        function.locals = function.locals.max(function.next_register);
        Ok(register)
    }

    pub(crate) fn open_block(&mut self, kind: BlockKind) {
        let base = self.current().next_register;
        self.current().blocks.push(Block { kind, names: Vec::new(), base, captures: false });
    }

    /// Hoisting: declare the `let`, `fn` and import names of a block's
    /// statements in the open block.
    pub(crate) fn declare_block_names(&mut self, statements: &[Statement]) -> Result<(), String> {
        for statement in statements {
            for name in declared_names(statement) {
                self.declare(&name, false)?;
            }
        }
        Ok(())
    }

    /// Open a block and declare its names (hoisting). Its functions are
    /// resolved here, before its statements, as the evaluator creates them.
    fn push_block(&mut self, kind: BlockKind, statements: &[Statement]) -> Result<(), String> {
        self.open_block(kind);
        self.declare_block_names(statements)?;
        self.hoist_functions(statements)
    }

    fn hoist_functions(&mut self, statements: &[Statement]) -> Result<(), String> {
        for statement in statements {
            if let Statement::Assignment(assignment) = statement
                && let Expression::Function { params, body, .. } = &assignment.value
            {
                self.function(Some(&assignment.name.0), params, body)?;
                self.initialize(&assignment.name.0);
            }
        }
        Ok(())
    }

    pub(crate) fn declare(&mut self, name: &str, initialized: bool) -> Result<u16, String> {
        let kind = self.current().blocks.last().expect("a block is open").kind;
        if let Some(existing) = self
            .current()
            .blocks
            .last()
            .and_then(|block| block.names.iter().find(|declared| declared.name == name))
        {
            return Ok(existing.home);
        }
        let home = if kind == BlockKind::Module {
            let slot = self.module_slots.len();
            self.module_slots.push(name.to_string());
            u16::try_from(slot).map_err(|_| "more than 65535 module slots".to_string())?
        } else {
            u16::from(self.allocate_register()?)
        };
        let block = self.current().blocks.last_mut().expect("a block is open");
        block.names.push(Declared { name: name.to_string(), home, initialized });
        Ok(home)
    }

    pub(crate) fn initialize(&mut self, name: &str) {
        if let Some(declared) = self
            .current()
            .blocks
            .last_mut()
            .and_then(|block| block.names.iter_mut().find(|declared| declared.name == name))
        {
            declared.initialized = true;
        }
    }

    /// Close the innermost block, recording a `CLOSE` if it declared a
    /// captured local, and free its registers. Returns its first register
    /// and whether a closure captured one of its locals.
    pub(crate) fn pop_block(&mut self) -> (u8, bool) {
        let function = self.current();
        let block = function.blocks.pop().expect("a block is open");
        function.next_register = block.base;
        if block.captures {
            let at = match block.kind {
                BlockKind::Loop => CloseAt::LoopIteration,
                _ => CloseAt::BlockExit,
            };
            let close = Close { function: function.path.clone(), from_register: block.base, at };
            self.closes.push(close);
        }
        (block.base, block.captures)
    }

    fn statements(&mut self, statements: &[Statement]) -> Result<(), String> {
        for statement in statements {
            self.statement(statement)?;
        }
        Ok(())
    }

    fn block(&mut self, kind: BlockKind, block: &BlockStatement) -> Result<(), String> {
        self.push_block(kind, &block.statements)?;
        self.statements(&block.statements)?;
        self.pop_block();
        Ok(())
    }

    fn statement(&mut self, statement: &Statement) -> Result<(), String> {
        match statement {
            Statement::Assignment(assignment) => {
                // Hoisting already resolved functions.
                if !matches!(assignment.value, Expression::Function { .. }) {
                    self.expression(&assignment.value)?;
                    self.initialize(&assignment.name.0);
                }
                let resolution = self.lookup(&assignment.name.0, false);
                self.record(&assignment.name.0, resolution, true);
            }
            Statement::Reassign { target, value } => {
                self.expression(value)?;
                match target {
                    Expression::Identifier(name) => {
                        let in_body = self.current().in_body();
                        let resolution = match self.lookup(&name.0, false) {
                            _ if in_body && matches!(name.0.as_str(), "name" | "id" | "guid" | "class") => {
                                Resolution::Property
                            }
                            Resolution::Unresolved | Resolution::Host if in_body => Resolution::Property,
                            resolution => resolution,
                        };
                        self.record(&name.0, resolution, true);
                    }
                    other => self.expression(other)?,
                }
            }
            Statement::Return(ret) => {
                if let Some(value) = &ret.value {
                    self.expression(value)?;
                }
            }
            Statement::If(statement) => self.if_statement(statement)?,
            Statement::Block(block) => self.block(BlockKind::Plain, block)?,
            Statement::Expression(expression) => self.expression(expression)?,
            Statement::ForIn { binding, iterable, body } => {
                self.expression(iterable)?;
                // The loop variable and the body's locals are fresh each
                // iteration: one loop block holds both.
                // The binding is declared first, so it is the loop block's
                // first register (the compiler's iterator writes it there).
                self.open_block(BlockKind::Loop);
                let register = self.declare(&binding.0, true)?;
                self.declare_block_names(&body.statements)?;
                self.hoist_functions(&body.statements)?;
                self.record(&binding.0, Resolution::Local(register as u8), true);
                self.statements(&body.statements)?;
                self.pop_block();
            }
            Statement::While { condition, body } => {
                self.expression(condition)?;
                self.block(BlockKind::Loop, body)?;
            }
            Statement::Break | Statement::Continue => {}
            Statement::Import { items, .. } => {
                for item in items {
                    let name = match item {
                        ImportItem::Named(name) => name,
                        ImportItem::NamedAlias { alias, .. } | ImportItem::PositionalAlias { alias, .. } => alias,
                    };
                    self.initialize(&name.0);
                    let resolution = self.lookup(&name.0, false);
                    self.record(&name.0, resolution, true);
                }
            }
            Statement::TypeDecl { .. } => {}
        }
        Ok(())
    }

    fn if_statement(&mut self, statement: &IfStatement) -> Result<(), String> {
        self.expression(&statement.condition)?;
        self.block(BlockKind::Plain, &statement.then_branch)?;
        match &statement.else_branch {
            Some(ElseBranch::Block(block)) => self.block(BlockKind::Plain, block),
            Some(ElseBranch::If(nested)) => self.if_statement(nested),
            None => Ok(()),
        }
    }

    fn function(&mut self, name: Option<&str>, params: &[Ident], body: &BlockStatement) -> Result<(), String> {
        self.open_function(name, params)?;
        self.block(BlockKind::Plain, body)?;
        self.close_function();
        Ok(())
    }

    /// Start a function: a new frame whose parameters are its first
    /// registers. The caller then handles the body as a block.
    pub(crate) fn open_function(&mut self, name: Option<&str>, params: &[Ident]) -> Result<(), String> {
        let name = name.map_or_else(
            || {
                self.anonymous += 1;
                format!("fn#{}", self.anonymous)
            },
            str::to_string,
        );
        let path = format!("{} > {name}", self.current().path);
        let params: Vec<String> = params.iter().map(|param| param.0.clone()).collect();
        self.functions.push(FunctionState::new(name, params.clone(), path));
        // Parameters live in their own block, below the body's locals.
        self.current().blocks.push(Block { kind: BlockKind::Plain, names: Vec::new(), base: 0, captures: false });
        for param in &params {
            self.declare(param, true)?;
        }
        Ok(())
    }

    /// End the innermost function; returns what the compiler needs (its
    /// register count and upvalue descriptors).
    pub(crate) fn close_function(&mut self) -> ResolvedFunction {
        let function = self.functions.pop().expect("a function is open");
        if !function.captured.is_empty() {
            self.closes.push(Close { function: function.path.clone(), from_register: 0, at: CloseAt::Return });
        }
        let finished = function.finish();
        self.current().functions.push(finished.clone());
        finished
    }

    fn expression(&mut self, expression: &Expression) -> Result<(), String> {
        match expression {
            Expression::String(_)
            | Expression::Number(_)
            | Expression::Dimension(..)
            | Expression::Bool(_)
            | Expression::Null => {}
            Expression::Type(ty) => self.type_names(ty),
            Expression::Identifier(name) => {
                let resolution = self.lookup(&name.0, false);
                self.record(&name.0, resolution, false);
            }
            Expression::Array(items) => {
                for item in items {
                    self.expression(item)?;
                }
            }
            Expression::Table(fields) => {
                for field in fields {
                    self.expression(&field.value)?;
                }
            }
            Expression::Index { base, index } => {
                self.expression(base)?;
                self.expression(index)?;
            }
            Expression::Call(call) => {
                match call.callee.as_ref() {
                    Expression::Identifier(name) => {
                        let resolution = match self.lookup(&name.0, false) {
                            Resolution::Unresolved | Resolution::Host if self.current().in_body() => {
                                Resolution::BuilderCall
                            }
                            resolution => resolution,
                        };
                        self.record(&name.0, resolution, false);
                    }
                    callee => self.expression(callee)?,
                }
                for arg in &call.args {
                    self.expression(arg)?;
                }
            }
            Expression::Component(component) => {
                for constructor in &component.constructors {
                    for arg in &constructor.args {
                        self.expression(arg)?;
                    }
                }
                self.block(BlockKind::Body, &component.body)?;
            }
            Expression::BinaryOp { op: BinOpKind::Dot, lhs, rhs } => {
                self.expression(lhs)?;
                // The right side names a field or method, not a variable.
                match rhs.as_ref() {
                    Expression::Identifier(_) => {}
                    Expression::Call(call) => {
                        for arg in &call.args {
                            self.expression(arg)?;
                        }
                    }
                    other => self.expression(other)?,
                }
            }
            Expression::BinaryOp { lhs, rhs, .. } => {
                self.expression(lhs)?;
                self.expression(rhs)?;
            }
            Expression::UnaryOp { operand, .. } => self.expression(operand)?,
            Expression::Function { params, body, .. } => self.function(None, params, body)?,
        }
        Ok(())
    }

    fn type_names(&mut self, ty: &TypeExpression) {
        match ty {
            TypeExpression::Named { name, .. } => {
                let resolution = self.lookup(&name.0, false);
                self.record(&name.0, resolution, false);
            }
            TypeExpression::Record { fields, .. } => {
                for field in fields {
                    self.type_names(&field.ty);
                }
            }
        }
    }

    pub(crate) fn record(&mut self, name: &str, resolution: Resolution, write: bool) {
        let function = self.current().path.clone();
        self.uses.push(Use { function, name: name.to_string(), resolution, write });
    }

    /// Resolve `name` from the innermost function. `from_closure` is true
    /// when an inner function is looking outward: then a declared but not
    /// yet initialized `let` counts (the closure captured it).
    pub(crate) fn lookup(&mut self, name: &str, from_closure: bool) -> Resolution {
        let depth = self.functions.len() - 1;
        self.lookup_in(depth, name, from_closure)
    }

    fn lookup_in(&mut self, depth: usize, name: &str, from_closure: bool) -> Resolution {
        let function = &self.functions[depth];
        for (block_index, block) in function.blocks.iter().enumerate().rev() {
            let Some(declared) = block.names.iter().find(|declared| declared.name == name) else {
                continue;
            };
            if !declared.initialized && !from_closure {
                continue;
            }
            if block.kind == BlockKind::Module {
                return Resolution::Module(declared.home);
            }
            let register = declared.home as u8;
            if from_closure {
                let function = &mut self.functions[depth];
                function.captured.insert(register);
                function.blocks[block_index].captures = true;
            }
            return Resolution::Local(register);
        }
        if depth == 0 {
            return match Builtin::from_name(name) {
                Some(builtin) => Resolution::Builtin(builtin),
                None if (self.provided)(name) => Resolution::Host,
                None => Resolution::Unresolved,
            };
        }
        let upvalue = match self.lookup_in(depth - 1, name, true) {
            Resolution::Local(register) => UpvalueDesc {
                name: name.to_string(),
                from_parent_local: true,
                index: register,
            },
            Resolution::Upvalue(index) => UpvalueDesc {
                name: name.to_string(),
                from_parent_local: false,
                index,
            },
            other => return other,
        };
        let function = &mut self.functions[depth];
        let index = match function.upvalues.iter().position(|existing| *existing == upvalue) {
            Some(index) => index,
            None => {
                function.upvalues.push(upvalue);
                function.upvalues.len() - 1
            }
        };
        Resolution::Upvalue(index as u8)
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
                ImportItem::NamedAlias { alias, .. } | ImportItem::PositionalAlias { alias, .. } => alias.0.clone(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(source: &str) -> Resolved {
        let tokens = crate::MeowMeowTokenizer::new(source).tokenize().unwrap();
        let program = crate::MeowMeowParser::with_open_component_names_namespaces_and_static_apis(
            tokens,
            Vec::<String>::new(),
            Vec::<String>::new(),
            Vec::<String>::new(),
        )
        .parse_program()
        .unwrap();
        resolve(&program, |name| name == "Transform").unwrap()
    }

    /// The resolutions of `name` in `function`, in order.
    fn uses(resolved: &Resolved, function: &str, name: &str) -> Vec<String> {
        resolved
            .uses
            .iter()
            .filter(|used| used.function == function && used.name == name)
            .map(|used| format!("{}{}", used.resolution, if used.write { "!" } else { "" }))
            .collect()
    }

    fn function<'a>(resolved: &'a ResolvedFunction, name: &str) -> &'a ResolvedFunction {
        resolved
            .functions
            .iter()
            .find(|function| function.name == name)
            .unwrap_or_else(|| panic!("no function {name} in {}", resolved.name))
    }

    #[test]
    fn params_and_locals_get_registers_and_top_level_names_module_slots() {
        let r = resolved("let scale = 2\nfn add(a, b) {\n let c = a + b * scale\n return c\n}");
        assert_eq!(r.module_slots, ["scale", "add"]);
        let add = "<module> > add";
        assert_eq!(uses(&r, add, "a"), ["r0"]);
        assert_eq!(uses(&r, add, "b"), ["r1"]);
        assert_eq!(uses(&r, add, "c"), ["r2!", "r2"]);
        assert_eq!(uses(&r, add, "scale"), ["m0"], "module slots are not captured");
        assert_eq!(function(&r.main, "add").locals, 3);
        assert!(function(&r.main, "add").upvalues.is_empty());
    }

    #[test]
    fn a_captured_local_becomes_an_upvalue_and_its_function_closes_on_return() {
        let r = resolved("fn counter() {\n let n = 0\n return fn() {\n n = n + 1\n return n\n }\n}");
        let inner = "<module> > counter > fn#1";
        assert_eq!(uses(&r, inner, "n"), ["u0", "u0!", "u0"]);
        let counter = function(&r.main, "counter");
        assert_eq!(counter.captured, BTreeSet::from([0]));
        assert_eq!(
            counter.functions[0].upvalues,
            [UpvalueDesc { name: "n".into(), from_parent_local: true, index: 0 }]
        );
        assert!(r.closes.contains(&Close {
            function: "<module> > counter".into(),
            from_register: 0,
            at: CloseAt::Return,
        }));
    }

    #[test]
    fn an_upvalue_of_an_upvalue_chains_through_the_middle_closure() {
        let r = resolved("fn outer() {\n let x = 1\n return fn() {\n return fn() { return x }\n }\n}");
        let outer = function(&r.main, "outer");
        let middle = &outer.functions[0];
        let inner = &middle.functions[0];
        assert_eq!(middle.upvalues, [UpvalueDesc { name: "x".into(), from_parent_local: true, index: 0 }]);
        assert_eq!(inner.upvalues, [UpvalueDesc { name: "x".into(), from_parent_local: false, index: 0 }]);
    }

    #[test]
    fn a_loop_variable_captured_by_a_closure_closes_each_iteration() {
        let r = resolved(
            "fn handlers() {\n let fs = []\n for i in [1, 2] {\n fs.push(fn() { return i })\n }\n return fs\n}",
        );
        let handlers = "<module> > handlers";
        assert_eq!(uses(&r, handlers, "i"), ["r1!"]);
        assert!(r.closes.contains(&Close {
            function: handlers.into(),
            from_register: 1,
            at: CloseAt::LoopIteration,
        }));
    }

    #[test]
    fn hoisted_functions_resolve_forward_and_mutual_references() {
        let r = resolved(
            "fn outer() {\n fn a() { return b() }\n fn b() { return a() }\n return a()\n}",
        );
        assert_eq!(uses(&r, "<module> > outer > a", "b"), ["u0"]);
        assert_eq!(uses(&r, "<module> > outer > b", "a"), ["u0"]);
        assert_eq!(uses(&r, "<module> > outer", "a"), ["r0!", "r0"]);
    }

    #[test]
    fn before_its_let_runs_a_name_refers_to_the_outer_variable() {
        let r = resolved("fn f(x) {\n if true {\n let y = x\n let x = 2\n return x + y\n }\n}");
        let f = "<module> > f";
        // `let y = x` reads the parameter; after `let x = 2`, the inner x.
        // The block hoists y (r1) and x (r2) when it starts.
        assert_eq!(uses(&r, f, "x"), ["r0", "r2!", "r2"]);
    }

    #[test]
    fn a_closure_sees_a_later_let_of_its_block() {
        let r = resolved("fn f() {\n fn read() { return later }\n let later = 3\n return read()\n}");
        assert_eq!(uses(&r, "<module> > f > read", "later"), ["u0"]);
        assert_eq!(function(&r.main, "f").captured, BTreeSet::from([1]));
    }

    #[test]
    fn a_call_cannot_reach_its_callers_variables() {
        let r = resolved("fn helper() { return secret }\nfn caller() {\n let secret = 42\n return helper()\n}");
        assert_eq!(uses(&r, "<module> > helper", "secret"), ["unresolved"]);
        assert!(r.unresolved().contains("secret"));
    }

    #[test]
    fn builtins_host_names_builder_calls_and_properties() {
        let r = resolved(
            "let xs = [1]\nlet n = len(xs)\nTransform {\n name = \"root\"\n scale(n)\n let k = n\n }",
        );
        assert_eq!(uses(&r, "<module>", "len"), ["builtin len"]);
        assert_eq!(uses(&r, "<module>", "name"), ["property!"]);
        assert_eq!(uses(&r, "<module>", "scale"), ["builder call"]);
        assert_eq!(uses(&r, "<module>", "k"), ["r0!"], "a body's let is a local");
        assert!(r.unresolved().is_empty(), "{:?}", r.unresolved());
    }

    #[test]
    fn field_and_method_names_are_not_variables() {
        let r = resolved("let state = { count = 0 }\nstate.count = state.count + 1\nstate.reset()");
        assert_eq!(uses(&r, "<module>", "count"), Vec::<String>::new());
        assert_eq!(uses(&r, "<module>", "reset"), Vec::<String>::new());
        assert_eq!(uses(&r, "<module>", "state"), ["m0!", "m0", "m0", "m0"]);
    }

    #[test]
    fn the_dump_lists_every_use_and_close() {
        let r = resolved("fn f() {\n let n = 1\n return fn() { return n }\n}");
        let dump = r.to_string();
        assert!(dump.contains("<module> > f > fn#1: n -> u0"), "{dump}");
        assert!(dump.contains("<module> > f: close r0.. at Return"), "{dump}");
    }
}

//! The compiler (meowbyte slices D and E): syntax tree to register code.
//!
//! Names resolve as code is emitted, through the resolver's scope
//! bookkeeping ([`Resolver`]), in the resolver's traversal order: a block's
//! hoisted functions first (their closures are created at block entry, as
//! the tree walker creates them), then its statements.
//!
//! Registers: a function's parameters, then each block's locals (declared
//! when the block starts), then temporaries above them. Every expression
//! helper frees the temporaries it allocated before returning, so a
//! statement starts and ends with only locals live.
//!
//! Host features (component expressions, `->` queries, imports other than
//! `"types"`, component fields and methods, `on`, `query`, `world`) compile
//! to code that fails when it runs, so a program that never reaches them
//! behaves as on the tree walker. They arrive in slices F and G.
use std::sync::Arc;

use super::chunk::{Constant, OpCode, Proto, abc, abx, asbx};
use super::resolve::{BlockKind, Builtin, Resolution, Resolver};
use crate::ast::{
    BinOpKind, BlockStatement, ComponentExpression, ElseBranch, Expression, Ident, IfStatement,
    ImportItem, Statement, TypeExpression, UnaryOpKind,
};
use crate::block_effect_analyzer::{BlockEffectAnalyzer, EffectKind, classify_statement};
use crate::runtime::{Catalog, ComponentBodyMode, ComponentSpec, api_key};
use crate::types::TypeTag;

/// The compiled program and the module's slot names afterwards.
pub struct Compiled {
    pub main: Arc<Proto>,
    pub module_slots: Vec<String>,
    /// Top-level names declared with `export`.
    pub exports: Vec<String>,
    /// Whether the program has top-level expression statements, whose last
    /// value is the evaluation's result.
    pub has_result: bool,
}

/// Compile a program. `module_slots` are the session's top-level names from
/// earlier evaluations (they keep their slots); `provided` names what the
/// host supplies.
pub(crate) fn compile(
    program: &BlockStatement,
    source: &str,
    module_slots: &[String],
    provided: &dyn Fn(&str) -> bool,
    catalog: Option<&Catalog>,
) -> Result<Compiled, String> {
    let mut compiler = Compiler {
        scopes: Resolver::new(provided),
        protos: vec![Proto::new("<module>", 0)],
        loops: vec![Vec::new()],
        bodies: vec![Vec::new()],
        catalog,
        guard_statements: false,
        source,
        line: 0,
    };
    compiler.scopes.open_block(BlockKind::Module);
    compiler.scopes.seed_module(module_slots)?;
    // r0 holds the value of the last top-level expression statement.
    let result = compiler.scopes.allocate_register()?;
    let has_result = program
        .statements
        .iter()
        .any(|statement| matches!(statement, Statement::Expression(_)));
    compiler.emit(abc(OpCode::LoadNull, result, 0, 0));
    compiler.block_body(program, Some(result))?;
    compiler.scopes.pop_block();
    compiler.emit(abc(OpCode::Return, result, 1, 0));
    let mut main = compiler.protos.pop().expect("module proto");
    let (resolved, module_slots) = compiler.scopes.finish_main();
    main.max_registers = resolved.locals;
    let exports = program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::Assignment(assignment) if assignment.exported => Some(assignment.name.0.clone()),
            _ => None,
        })
        .collect();
    Ok(Compiled { main: Arc::new(main), module_slots, exports, has_result })
}

enum FieldKey {
    Constant(u8),
    Register(u8),
}

struct Loop {
    /// The loop block's first register: `CLOSE` from here ends an iteration.
    base: u8,
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

/// A component body being compiled: its statements add to the tree.
struct Body {
    tree: u8,
    props_only: bool,
    spec: Option<std::sync::Arc<ComponentSpec>>,
}

struct Compiler<'s, 'p> {
    scopes: Resolver<'p>,
    protos: Vec<Proto>,
    /// Open loops, per function being compiled.
    loops: Vec<Vec<Loop>>,
    /// Open component bodies, per function being compiled.
    bodies: Vec<Vec<Body>>,
    catalog: Option<&'p Catalog>,
    /// The next block's top-level statements get keyframe pass guards
    /// (a deferred body).
    guard_statements: bool,
    source: &'s str,
    line: u32,
}

impl Compiler<'_, '_> {
    fn body(&self) -> Option<&Body> {
        self.bodies.last().and_then(|bodies| bodies.last())
    }

    fn spec(&self, component: &str) -> Option<std::sync::Arc<ComponentSpec>> {
        self.catalog.and_then(|catalog| catalog.components.get(&component.to_lowercase()).cloned())
    }

    /// Inside a function, a returned tree becomes live at the call boundary
    /// (the tree walker's `register_live_component_value`).
    fn in_function(&self) -> bool {
        self.protos.len() > 1
    }
    fn proto(&mut self) -> &mut Proto {
        self.protos.last_mut().expect("a function is being compiled")
    }

    fn emit(&mut self, instruction: u32) -> usize {
        let line = self.line;
        self.proto().emit(instruction, line)
    }

    fn pc(&self) -> usize {
        self.protos.last().expect("a function is being compiled").code.len()
    }

    fn jump_here(&mut self, at: usize) {
        let target = self.pc();
        self.proto().patch_jump(at, target);
    }

    fn jump_back(&mut self, op: OpCode, a: u8, target: usize) {
        let offset = target as i32 - (self.pc() as i32 + 1);
        self.emit(asbx(op, a, offset));
    }

    fn constant(&mut self, constant: Constant) -> u16 {
        self.proto().constant(constant)
    }

    fn temp(&mut self) -> Result<u8, String> {
        self.scopes.allocate_register()
    }

    fn fail(&mut self, message: String) {
        let k = self.constant(Constant::String(message.into()));
        self.emit(abx(OpCode::Fail, 0, k));
    }

    /// Hoisting for the open block: its functions become closures now.
    fn hoist(&mut self, statements: &[Statement]) -> Result<(), String> {
        for statement in statements {
            if let Statement::Assignment(assignment) = statement
                && let Expression::Function { params, body, .. } = &assignment.value
            {
                let name = &assignment.name.0;
                let mark = self.scopes.next_register();
                let register = self.temp()?;
                self.function(Some(name), params, body, register)?;
                self.scopes.initialize(name);
                let target = self.scopes.lookup(name, false);
                self.store(&target, name, register)?;
                self.scopes.set_next_register(mark);
            }
        }
        Ok(())
    }

    /// Declarations, hoisted functions, then statements of the open block.
    /// `result`: at the top level, where expression statements' values go.
    fn block_body(&mut self, block: &BlockStatement, result: Option<u8>) -> Result<(), String> {
        let guard = std::mem::take(&mut self.guard_statements);
        self.scopes.declare_block_names(&block.statements)?;
        self.hoist(&block.statements)?;
        for (index, statement) in block.statements.iter().enumerate() {
            if let Some(span) = block.span_of(index) {
                self.line = span.line_column(self.source).0 as u32;
            }
            let mark = self.scopes.next_register();
            let skip = if guard { Some(self.phase_guard(statement)?) } else { None };
            self.statement(statement, result)?;
            if let Some(skip) = skip {
                self.jump_here(skip);
            }
            self.scopes.set_next_register(mark);
        }
        Ok(())
    }

    /// A keyframe body statement runs in the audio pass if it is statically
    /// audio or a call on a variable holding an audio component, otherwise
    /// in the visual pass (the tree walker's `is_audio_statement`).
    fn phase_guard(&mut self, statement: &Statement) -> Result<usize, String> {
        let mode = if classify_statement(statement) == EffectKind::Audio {
            255
        } else if let Statement::Expression(Expression::Call(call)) = statement
            && let Expression::BinaryOp { op: BinOpKind::Dot, lhs, .. } = call.callee.as_ref()
            && let Expression::Identifier(name) = lhs.as_ref()
            && let resolution @ (Resolution::Local(_) | Resolution::Upvalue(_) | Resolution::Module(_)) =
                self.scopes.lookup(&name.0, false)
        {
            let reg = self.temp()?;
            self.load(&resolution, &name.0, reg);
            reg
        } else {
            254
        };
        Ok(self.emit(asbx(OpCode::PhaseGuard, mode, 0)))
    }

    fn block(&mut self, kind: BlockKind, block: &BlockStatement) -> Result<(), String> {
        self.scopes.open_block(kind);
        self.block_body(block, None)?;
        let (base, captures) = self.scopes.pop_block();
        if captures {
            self.emit(abc(OpCode::Close, base, 0, 0));
        }
        Ok(())
    }

    fn statement(&mut self, statement: &Statement, result: Option<u8>) -> Result<(), String> {
        if self.body().is_some() && self.body_statement(statement)? {
            return Ok(());
        }
        match statement {
            Statement::Assignment(assignment) => {
                let name = &assignment.name.0;
                if matches!(assignment.value, Expression::Function { .. }) {
                    // Hoisted: created at block entry.
                    let resolution = self.scopes.lookup(name, false);
                    self.scopes.record(name, resolution, true);
                    return Ok(());
                }
                let value = self.temp()?;
                self.expression(&assignment.value, value)?;
                if assignment.exported {
                    // `import ast` gets the tree as written, before it is live.
                    let name_reg = self.temp()?;
                    let k = self.constant(Constant::String(name.as_str().into()));
                    self.emit(abx(OpCode::LoadK, name_reg, k));
                    self.emit(abc(OpCode::Template, value, name_reg, 0));
                }
                self.emit(abc(OpCode::Live, value, 0, 0));
                self.scopes.initialize(name);
                let target = self.scopes.lookup(name, false);
                self.scopes.record(name, target.clone(), true);
                self.store(&target, name, value)?;
            }
            Statement::Reassign { target, value } => {
                let reg = self.temp()?;
                match target {
                    Expression::Identifier(name) => {
                        self.expression(value, reg)?;
                        self.emit(abc(OpCode::Live, reg, 0, 0));
                        let target = self.scopes.lookup(&name.0, false);
                        self.scopes.record(&name.0, target.clone(), true);
                        self.store(&target, &name.0, reg)?;
                    }
                    Expression::Index { base, index } => {
                        let base = self.operand(base)?;
                        let index = self.operand(index)?;
                        self.expression(value, reg)?;
                        self.emit(abc(OpCode::Live, reg, 0, 0));
                        self.emit(abc(OpCode::SetIndex, base, index, reg));
                    }
                    Expression::BinaryOp { op: BinOpKind::Dot, lhs, rhs } => {
                        let base = self.operand(lhs)?;
                        let Expression::Identifier(key) = rhs.as_ref() else {
                            self.fail("table field must be an identifier".into());
                            return Ok(());
                        };
                        self.expression(value, reg)?;
                        self.emit(abc(OpCode::Live, reg, 0, 0));
                        self.set_field(base, &key.0, reg)?;
                    }
                    _ => self.fail("unsupported reassignment target".into()),
                }
            }
            Statement::Return(ret) => match &ret.value {
                Some(value) => {
                    let reg = self.operand(value)?;
                    if self.in_function() {
                        // Live in a temporary: `reg` may be a local.
                        let live = self.temp()?;
                        self.emit(abc(OpCode::Move, live, reg, 0));
                        self.emit(abc(OpCode::Live, live, 0, 0));
                        self.emit(abc(OpCode::Return, live, 1, 0));
                    } else {
                        self.emit(abc(OpCode::Return, reg, 1, 0));
                    }
                }
                None => {
                    self.emit(abc(OpCode::Return, 0, 0, 0));
                }
            },
            Statement::If(statement) => self.if_statement(statement)?,
            Statement::Block(block) => self.block(BlockKind::Plain, block)?,
            Statement::Expression(expression) => {
                // Trees are emitted, live components attached to the root.
                let reg = match result {
                    Some(result) => result,
                    None => self.temp()?,
                };
                self.expression(expression, reg)?;
                self.emit(abc(OpCode::StmtValue, reg, 0, 0));
            }
            Statement::ForIn { binding, iterable, body } => self.for_in(binding, iterable, body)?,
            Statement::While { condition, body } => self.while_loop(condition, body)?,
            Statement::Break | Statement::Continue => {
                let Some(open) = self.loops.last().and_then(|loops| loops.last()) else {
                    return Err(format!("line {}: break or continue outside a loop", self.line));
                };
                let base = open.base;
                // The iteration's captured locals close before leaving it.
                self.emit(abc(OpCode::Close, base, 0, 0));
                let jump = self.emit(asbx(OpCode::Jmp, 0, 0));
                let open = self.loops.last_mut().unwrap().last_mut().unwrap();
                if matches!(statement, Statement::Break) {
                    open.breaks.push(jump);
                } else {
                    open.continues.push(jump);
                }
            }
            Statement::Import { items, path, ast } => self.import(items, path, *ast)?,
        }
        Ok(())
    }

    /// Statements a component body treats specially: builder calls,
    /// properties, and expression values that join the tree. `false`: an
    /// ordinary statement.
    fn body_statement(&mut self, statement: &Statement) -> Result<bool, String> {
        let body = self.body().expect("inside a component body");
        let (tree, props_only, spec) = (body.tree, body.props_only, body.spec.clone());
        match statement {
            Statement::Expression(expression) => {
                if let Expression::Call(call) = expression
                    && let Expression::Identifier(method) = call.callee.as_ref()
                    && self.is_builder_call(&method.0)
                {
                    self.scopes.record(&method.0, Resolution::BuilderCall, false);
                    self.tree_op(tree, &method.0, &call.args, 1)?;
                    return Ok(true);
                }
                let reg = self.temp()?;
                self.expression(expression, reg)?;
                self.emit(abc(OpCode::TreeAdd, tree, reg, 0));
                Ok(true)
            }
            Statement::Reassign { target: Expression::Identifier(name), value } => {
                let resolution = self.scopes.lookup(&name.0, false);
                let variable = matches!(
                    resolution,
                    Resolution::Local(_) | Resolution::Upvalue(_) | Resolution::Module(_) | Resolution::Builtin(_)
                );
                let property = props_only
                    || matches!(name.0.as_str(), "name" | "id" | "guid" | "class")
                    || (!variable && spec.as_ref().is_none_or(|spec| spec.properties.contains_key(&name.0)));
                if !property {
                    return Ok(false);
                }
                self.scopes.record(&name.0, Resolution::Property, true);
                self.tree_op(tree, &name.0, std::slice::from_ref(value), 2)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// The tree walker's `is_component_body_builder_call`: a name that is not
    /// a variable, a builtin or a host API.
    fn is_builder_call(&mut self, name: &str) -> bool {
        let variable = matches!(
            self.scopes.lookup(name, false),
            Resolution::Local(_) | Resolution::Upvalue(_) | Resolution::Module(_)
        );
        if variable || matches!(name, "print" | "assert" | "range" | "len" | "byte_len" | "query" | "query_all") {
            return false;
        }
        !self
            .catalog
            .is_some_and(|catalog| catalog.builtins.contains(name) || catalog.apis.contains_key(&api_key(None, name)))
    }

    /// `TREEOP`: R[op] tree, R[op+1] name, then the arguments.
    fn tree_op(&mut self, tree: u8, name: &str, args: &[Expression], kind: u8) -> Result<(), String> {
        let mark = self.scopes.next_register();
        let op = self.temp()?;
        self.emit(abc(OpCode::Move, op, tree, 0));
        let name_reg = self.temp()?;
        let k = self.constant(Constant::String(name.into()));
        self.emit(abx(OpCode::LoadK, name_reg, k));
        self.arguments(args)?;
        let argc = u8::try_from(args.len()).map_err(|_| "more than 255 arguments".to_string())?;
        self.emit(abc(OpCode::TreeOp, op, argc, kind));
        self.scopes.set_next_register(mark);
        Ok(())
    }

    /// A component expression: the tree, its header calls, then its body run
    /// now (adding to the tree) or kept as a deferred closure.
    fn component(&mut self, component: &ComponentExpression, target: u8) -> Result<(), String> {
        let tree = self.temp()?;
        let type_name = &component.component_type.0;
        let k = self.constant(Constant::String(type_name.as_str().into()));
        self.emit(abx(OpCode::Tree, tree, k));
        for (index, constructor) in component.constructors.iter().enumerate() {
            let kind = if index == 0 { 0 } else { 1 };
            self.tree_op(tree, &constructor.method.0, &constructor.args, kind)?;
        }
        let spec = self.spec(type_name);
        let mode = spec.as_ref().map_or(ComponentBodyMode::Standard, |spec| spec.body_mode);
        if mode == ComponentBodyMode::Deferred {
            let analysis = BlockEffectAnalyzer::analyze_keyframe_block(&component.body);
            let profile = crate::KeyframeEffectProfile::from(&analysis);
            let index = u8::try_from(self.proto().effect_profiles.len())
                .map_err(|_| "more than 256 deferred bodies in one function".to_string())?;
            self.proto().effect_profiles.push(profile);
            let closure = self.temp()?;
            self.guard_statements = true;
            self.function(None, &[], &component.body, closure)?;
            self.emit(abc(OpCode::TreeDefer, tree, closure, index));
        } else {
            self.scopes.open_block(BlockKind::Body);
            self.bodies.last_mut().expect("a function is open").push(Body {
                tree,
                props_only: mode == ComponentBodyMode::PropsOnly,
                spec,
            });
            self.block_body(&component.body, None)?;
            self.bodies.last_mut().expect("a function is open").pop();
            let (base, captures) = self.scopes.pop_block();
            if captures {
                self.emit(abc(OpCode::Close, base, 0, 0));
            }
        }
        self.emit(abc(OpCode::TreeEnd, tree, 0, 0));
        if tree != target {
            self.emit(abc(OpCode::Move, target, tree, 0));
        }
        Ok(())
    }

    /// Write register `value` to a resolved name.
    fn store(&mut self, target: &Resolution, name: &str, value: u8) -> Result<(), String> {
        match target {
            Resolution::Local(register) => {
                if *register != value {
                    self.emit(abc(OpCode::Move, *register, value, 0));
                }
            }
            Resolution::Upvalue(index) => {
                self.emit(abc(OpCode::SetUpval, value, *index, 0));
            }
            Resolution::Module(slot) => {
                self.emit(abx(OpCode::SetModule, value, *slot));
            }
            Resolution::Property | Resolution::BuilderCall => {
                self.fail(format!("component properties need meowbyte slice G ('{name}')"));
            }
            Resolution::Builtin(_) | Resolution::Host | Resolution::Unresolved => {
                self.fail(format!("reassignment: '{name}' is not defined"));
            }
        }
        Ok(())
    }

    fn if_statement(&mut self, statement: &IfStatement) -> Result<(), String> {
        let mark = self.scopes.next_register();
        let condition = self.operand(&statement.condition)?;
        let to_else = self.emit(asbx(OpCode::JmpIfFalse, condition, 0));
        self.scopes.set_next_register(mark);
        self.block(BlockKind::Plain, &statement.then_branch)?;
        match &statement.else_branch {
            None => self.jump_here(to_else),
            Some(branch) => {
                let to_end = self.emit(asbx(OpCode::Jmp, 0, 0));
                self.jump_here(to_else);
                match branch {
                    ElseBranch::Block(block) => self.block(BlockKind::Plain, block)?,
                    ElseBranch::If(nested) => self.if_statement(nested)?,
                }
                self.jump_here(to_end);
            }
        }
        Ok(())
    }

    fn for_in(&mut self, binding: &Ident, iterable: &Expression, body: &BlockStatement) -> Result<(), String> {
        // R[a] = the array (a copy), R[a+1] = index, R[a+2] = the binding.
        let a = self.temp()?;
        let _index = self.temp()?;
        self.expression(iterable, a)?;
        self.emit(abc(OpCode::IterPrep, a, 0, 0));
        self.scopes.open_block(BlockKind::Loop);
        let register = self.scopes.declare(&binding.0, true)? as u8;
        debug_assert_eq!(register, a + 2, "the loop binding follows the iterator registers");
        self.scopes.record(&binding.0, Resolution::Local(register), true);
        let top = self.pc();
        let exit = self.emit(asbx(OpCode::IterNext, a, 0));
        self.loops.last_mut().unwrap().push(Loop { base: register, breaks: Vec::new(), continues: Vec::new() });
        // The body's names live in the loop block: fresh each iteration.
        self.block_body(body, None)?;
        let open = self.loops.last_mut().unwrap().pop().unwrap();
        let next = self.pc();
        for jump in open.continues {
            self.proto().patch_jump(jump, next);
        }
        self.emit(abc(OpCode::Close, register, 0, 0));
        self.jump_back(OpCode::Jmp, 0, top);
        self.scopes.pop_block();
        self.jump_here(exit);
        for jump in open.breaks {
            self.jump_here(jump);
        }
        Ok(())
    }

    fn while_loop(&mut self, condition: &Expression, body: &BlockStatement) -> Result<(), String> {
        let top = self.pc();
        let mark = self.scopes.next_register();
        let test = self.operand(condition)?;
        let exit = self.emit(asbx(OpCode::JmpIfFalse, test, 0));
        self.scopes.set_next_register(mark);
        self.scopes.open_block(BlockKind::Loop);
        let base = self.scopes.next_register();
        self.loops.last_mut().unwrap().push(Loop { base, breaks: Vec::new(), continues: Vec::new() });
        self.block_body(body, None)?;
        let open = self.loops.last_mut().unwrap().pop().unwrap();
        let next = self.pc();
        for jump in open.continues {
            self.proto().patch_jump(jump, next);
        }
        self.emit(abc(OpCode::Close, base, 0, 0));
        self.jump_back(OpCode::Jmp, 0, top);
        self.scopes.pop_block();
        self.jump_here(exit);
        for jump in open.breaks {
            self.jump_here(jump);
        }
        Ok(())
    }

    fn import(&mut self, items: &[ImportItem], path: &str, ast: bool) -> Result<(), String> {
        for item in items {
            let (name, local) = match item {
                ImportItem::Named(name) => (&name.0, &name.0),
                ImportItem::NamedAlias { name, alias } => (&name.0, &alias.0),
                ImportItem::PositionalAlias { alias, .. } => (&alias.0, &alias.0),
            };
            let reg = self.temp()?;
            match (path, ast, TypeTag::from_name(name)) {
                ("types", false, Some(tag)) if !matches!(item, ImportItem::PositionalAlias { .. }) => {
                    let k = self.constant(Constant::TypeTag(tag));
                    self.emit(abx(OpCode::LoadK, reg, k));
                }
                ("types", _, _) => self.fail(format!("unknown type tag '{name}' in 'types'")),
                _ => {
                    // The module runs once per session (cached by source
                    // identity); each item reads one of its exports, its
                    // template (`import ast`) or a top-level tree by index.
                    let module = self.temp()?;
                    let specifier = self.constant(Constant::String(path.into()));
                    self.emit(abx(OpCode::ImportModule, module, specifier));
                    match item {
                        ImportItem::PositionalAlias { index, .. } => {
                            let index = u8::try_from(*index).map_err(|_| "positional import index above 255".to_string())?;
                            let op = if ast { OpCode::GetPositionalAst } else { OpCode::GetPositional };
                            self.emit(abc(op, reg, module, index));
                        }
                        _ => {
                            let export = self.key_constant(name)?;
                            let op = if ast { OpCode::GetTemplate } else { OpCode::GetExport };
                            self.emit(abc(op, reg, module, export));
                        }
                    }
                }
            }
            self.scopes.initialize(local);
            let target = self.scopes.lookup(local, false);
            self.scopes.record(local, target.clone(), true);
            self.store(&target, local, reg)?;
        }
        Ok(())
    }

    /// Compile a function and put its closure in `target`.
    fn function(&mut self, name: Option<&str>, params: &[Ident], body: &BlockStatement, target: u8) -> Result<(), String> {
        let line = self.line;
        self.scopes.open_function(name, params)?;
        let label = name.map_or_else(|| "fn".to_string(), str::to_string);
        let param_count = u8::try_from(params.len()).map_err(|_| format!("{label}: more than 255 parameters"))?;
        self.protos.push(Proto::new(label, param_count));
        self.loops.push(Vec::new());
        self.bodies.push(Vec::new());
        self.block(BlockKind::Plain, body)?;
        self.emit(abc(OpCode::Return, 0, 0, 0));
        self.bodies.pop();
        self.loops.pop();
        let resolved = self.scopes.close_function();
        let mut proto = self.protos.pop().expect("the function's proto");
        proto.max_registers = resolved.locals.max(param_count);
        proto.upvalues = resolved.upvalues;
        self.line = line;
        let parent = self.proto();
        let index = u16::try_from(parent.protos.len()).map_err(|_| "too many nested functions".to_string())?;
        parent.protos.push(Arc::new(proto));
        self.emit(abx(OpCode::Closure, target, index));
        Ok(())
    }

    fn key_constant(&mut self, key: &str) -> Result<u8, String> {
        let k = self.constant(Constant::String(key.into()));
        u8::try_from(k).map_err(|_| "more than 256 constants used as field names in one function".to_string())
    }

    /// A field name for GETFIELD/SETFIELD: its constant index, or, past 256
    /// constants, a register holding it (GETFIELDR/SETFIELDR).
    fn field_key(&mut self, key: &str) -> Result<FieldKey, String> {
        let k = self.constant(Constant::String(key.into()));
        if let Ok(k) = u8::try_from(k) {
            return Ok(FieldKey::Constant(k));
        }
        let reg = self.temp()?;
        self.emit(abx(OpCode::LoadK, reg, k));
        Ok(FieldKey::Register(reg))
    }

    fn get_field(&mut self, target: u8, base: u8, key: &str) -> Result<(), String> {
        match self.field_key(key)? {
            FieldKey::Constant(k) => self.emit(abc(OpCode::GetField, target, base, k)),
            FieldKey::Register(reg) => self.emit(abc(OpCode::GetFieldR, target, base, reg)),
        };
        Ok(())
    }

    fn set_field(&mut self, base: u8, key: &str, value: u8) -> Result<(), String> {
        match self.field_key(key)? {
            FieldKey::Constant(k) => self.emit(abc(OpCode::SetField, base, k, value)),
            FieldKey::Register(reg) => self.emit(abc(OpCode::SetFieldR, base, reg, value)),
        };
        Ok(())
    }

    /// A register holding `expression`'s value: a local's own register, or a
    /// new temporary.
    fn operand(&mut self, expression: &Expression) -> Result<u8, String> {
        if let Expression::Identifier(name) = expression
            && let Resolution::Local(register) = self.scopes.lookup(&name.0, false)
        {
            self.scopes.record(&name.0, Resolution::Local(register), false);
            return Ok(register);
        }
        let reg = self.temp()?;
        self.expression(expression, reg)?;
        Ok(reg)
    }

    /// Compile `expression` into register `target`, freeing any temporaries
    /// it needed.
    fn expression(&mut self, expression: &Expression, target: u8) -> Result<(), String> {
        let mark = self.scopes.next_register();
        self.expression_inner(expression, target)?;
        self.scopes.set_next_register(mark);
        Ok(())
    }

    fn expression_inner(&mut self, expression: &Expression, target: u8) -> Result<(), String> {
        match expression {
            Expression::String(text) => {
                let k = self.constant(Constant::String(text.as_str().into()));
                self.emit(abx(OpCode::LoadK, target, k));
            }
            Expression::Number(value) => {
                let k = self.constant(Constant::Number(*value));
                self.emit(abx(OpCode::LoadK, target, k));
            }
            Expression::Dimension(value, unit) => {
                let k = self.constant(Constant::Dimension(*value, *unit));
                self.emit(abx(OpCode::LoadK, target, k));
            }
            Expression::Bool(value) => {
                self.emit(abc(OpCode::LoadBool, target, u8::from(*value), 0));
            }
            Expression::Null => {
                self.emit(abc(OpCode::LoadNull, target, 0, 0));
            }
            Expression::Identifier(name) => {
                let resolution = self.scopes.lookup(&name.0, false);
                self.scopes.record(&name.0, resolution.clone(), false);
                self.load(&resolution, &name.0, target);
            }
            Expression::Array(items) => {
                self.emit(abc(OpCode::NewArray, target, 0, 0));
                for item in items {
                    let mark = self.scopes.next_register();
                    let reg = self.operand(item)?;
                    self.emit(abc(OpCode::Append, target, reg, 0));
                    self.scopes.set_next_register(mark);
                }
            }
            Expression::Table(fields) => {
                // Build in a temporary: field values may read `target`.
                let table = self.temp()?;
                self.emit(abc(OpCode::NewTable, table, 0, 0));
                for field in fields {
                    let mark = self.scopes.next_register();
                    let reg = self.operand(&field.value)?;
                    self.set_field(table, &field.name.0, reg)?;
                    self.scopes.set_next_register(mark);
                }
                self.emit(abc(OpCode::Move, target, table, 0));
            }
            Expression::Type(ty) => self.type_expression(ty, target)?,
            Expression::Index { base, index } => {
                let base = self.operand(base)?;
                let index = self.operand(index)?;
                self.emit(abc(OpCode::GetIndex, target, base, index));
            }
            Expression::Call(call) => self.call(&call.callee, &call.args, target)?,
            Expression::Component(component) => self.component(component, target)?,
            Expression::BinaryOp { op, lhs, rhs } => self.binary(op, lhs, rhs, target)?,
            Expression::UnaryOp { op, operand } => {
                let reg = self.operand(operand)?;
                let op = match op {
                    UnaryOpKind::Neg => OpCode::Neg,
                    UnaryOpKind::Not => OpCode::Not,
                };
                self.emit(abc(op, target, reg, 0));
            }
            Expression::Function { params, body, .. } => self.function(None, params, body, target)?,
        }
        Ok(())
    }

    /// Read a resolved name into `target`.
    fn load(&mut self, resolution: &Resolution, name: &str, target: u8) {
        match resolution {
            Resolution::Local(register) => {
                if *register != target {
                    self.emit(abc(OpCode::Move, target, *register, 0));
                }
            }
            Resolution::Upvalue(index) => {
                self.emit(abc(OpCode::GetUpval, target, *index, 0));
            }
            Resolution::Module(slot) => {
                self.emit(abx(OpCode::GetModule, target, *slot));
            }
            Resolution::Builtin(builtin) => {
                let index = Builtin::ALL.iter().position(|b| b == builtin).expect("listed builtin");
                self.emit(abx(OpCode::GetBuiltin, target, index as u16));
            }
            // As the tree walker does, a name nothing declares is a symbol.
            Resolution::Host | Resolution::Unresolved | Resolution::BuilderCall | Resolution::Property => {
                let k = self.constant(Constant::Symbol(name.into()));
                self.emit(abx(OpCode::LoadK, target, k));
            }
        }
    }

    fn type_expression(&mut self, ty: &TypeExpression, target: u8) -> Result<(), String> {
        match ty {
            TypeExpression::Named { name, .. } => {
                let resolution = self.scopes.lookup(&name.0, false);
                self.scopes.record(&name.0, resolution.clone(), false);
                self.load(&resolution, &name.0, target);
            }
            TypeExpression::Record { fields, .. } => {
                let base = self.temp()?;
                for field in fields {
                    let name = self.temp()?;
                    let tag = self.temp()?;
                    let k = self.constant(Constant::String(field.name.0.as_str().into()));
                    self.emit(abx(OpCode::LoadK, name, k));
                    let mark = self.scopes.next_register();
                    self.type_expression(&field.ty, tag)?;
                    self.scopes.set_next_register(mark);
                }
                let count = u8::try_from(fields.len()).map_err(|_| "more than 255 record fields".to_string())?;
                self.emit(abc(OpCode::MakeRecord, base, count, 0));
                self.emit(abc(OpCode::Move, target, base, 0));
            }
        }
        Ok(())
    }

    fn call(&mut self, callee: &Expression, args: &[Expression], target: u8) -> Result<(), String> {
        let argc = u8::try_from(args.len()).map_err(|_| "more than 255 call arguments".to_string())?;
        if let Expression::BinaryOp { op: BinOpKind::Dot, lhs, rhs } = callee {
            let Expression::Identifier(method) = rhs.as_ref() else {
                self.fail("invalid method name".into());
                return Ok(());
            };
            // R[base] receiver, R[base+1] method name, then the arguments.
            let base = self.temp()?;
            self.expression(lhs, base)?;
            let name = self.temp()?;
            let k = self.constant(Constant::String(method.0.as_str().into()));
            self.emit(abx(OpCode::LoadK, name, k));
            self.arguments(args)?;
            self.emit(abc(OpCode::Invoke, base, argc, 0));
            if base != target {
                self.emit(abc(OpCode::Move, target, base, 0));
            }
            return Ok(());
        }
        // R[base] callee, then the arguments; the result lands in R[base].
        let base = self.temp()?;
        self.expression(callee, base)?;
        self.arguments(args)?;
        self.emit(abc(OpCode::Call, base, argc, 1));
        if base != target {
            self.emit(abc(OpCode::Move, target, base, 0));
        }
        Ok(())
    }

    /// Arguments in consecutive registers after the callee.
    fn arguments(&mut self, args: &[Expression]) -> Result<(), String> {
        for arg in args {
            let reg = self.temp()?;
            self.expression(arg, reg)?;
        }
        Ok(())
    }

    fn binary(&mut self, op: &BinOpKind, lhs: &Expression, rhs: &Expression, target: u8) -> Result<(), String> {
        match op {
            BinOpKind::And | BinOpKind::Or => {
                // The value of the deciding operand, as in the tree walker.
                self.expression(lhs, target)?;
                let jump = if matches!(op, BinOpKind::And) { OpCode::JmpIfFalse } else { OpCode::JmpIfTrue };
                let skip = self.emit(asbx(jump, target, 0));
                self.expression(rhs, target)?;
                self.jump_here(skip);
            }
            BinOpKind::Dot => {
                let base = self.operand(lhs)?;
                let Expression::Identifier(key) = rhs else {
                    self.fail("table field must be an identifier".into());
                    return Ok(());
                };
                self.get_field(target, base, &key.0)?;
            }
            BinOpKind::Query => {
                let scope = self.operand(lhs)?;
                let selector = self.operand(rhs)?;
                self.emit(abc(OpCode::Query, target, scope, selector));
            }
            _ => {
                let a = self.operand(lhs)?;
                let b = self.operand(rhs)?;
                let (op, a, b) = match op {
                    BinOpKind::Add => (OpCode::Add, a, b),
                    BinOpKind::Sub => (OpCode::Sub, a, b),
                    BinOpKind::Mul => (OpCode::Mul, a, b),
                    BinOpKind::Div => (OpCode::Div, a, b),
                    BinOpKind::Rem => (OpCode::Rem, a, b),
                    BinOpKind::Eq => (OpCode::Eq, a, b),
                    BinOpKind::NotEq => (OpCode::Ne, a, b),
                    BinOpKind::Lt => (OpCode::Lt, a, b),
                    BinOpKind::LtEq => (OpCode::Le, a, b),
                    // Both operands are already evaluated, left to right.
                    BinOpKind::Gt => (OpCode::Lt, b, a),
                    BinOpKind::GtEq => (OpCode::Le, b, a),
                    _ => {
                        self.fail(format!("invalid binary operator {op:?}"));
                        return Ok(());
                    }
                };
                self.emit(abc(op, target, a, b));
            }
        }
        Ok(())
    }
}

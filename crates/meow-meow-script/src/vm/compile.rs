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
    BinOpKind, BlockStatement, ElseBranch, Expression, Ident, IfStatement, ImportItem, Statement,
    TypeExpression, UnaryOpKind,
};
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
pub fn compile(
    program: &BlockStatement,
    source: &str,
    module_slots: &[String],
    provided: &dyn Fn(&str) -> bool,
) -> Result<Compiled, String> {
    let mut compiler = Compiler {
        scopes: Resolver::new(provided),
        protos: vec![Proto::new("<module>", 0)],
        loops: vec![Vec::new()],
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

struct Loop {
    /// The loop block's first register: `CLOSE` from here ends an iteration.
    base: u8,
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

struct Compiler<'s, 'p> {
    scopes: Resolver<'p>,
    protos: Vec<Proto>,
    /// Open loops, per function being compiled.
    loops: Vec<Vec<Loop>>,
    source: &'s str,
    line: u32,
}

impl Compiler<'_, '_> {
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
        self.scopes.declare_block_names(&block.statements)?;
        self.hoist(&block.statements)?;
        for (index, statement) in block.statements.iter().enumerate() {
            if let Some(span) = block.span_of(index) {
                self.line = span.line_column(self.source).0 as u32;
            }
            let mark = self.scopes.next_register();
            self.statement(statement, result)?;
            self.scopes.set_next_register(mark);
        }
        Ok(())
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
                        let target = self.scopes.lookup(&name.0, false);
                        self.scopes.record(&name.0, target.clone(), true);
                        self.store(&target, &name.0, reg)?;
                    }
                    Expression::Index { base, index } => {
                        let base = self.operand(base)?;
                        let index = self.operand(index)?;
                        self.expression(value, reg)?;
                        self.emit(abc(OpCode::SetIndex, base, index, reg));
                    }
                    Expression::BinaryOp { op: BinOpKind::Dot, lhs, rhs } => {
                        let base = self.operand(lhs)?;
                        let Expression::Identifier(key) = rhs.as_ref() else {
                            self.fail("table field must be an identifier".into());
                            return Ok(());
                        };
                        self.expression(value, reg)?;
                        let k = self.key_constant(&key.0)?;
                        self.emit(abc(OpCode::SetField, base, k, reg));
                    }
                    _ => self.fail("unsupported reassignment target".into()),
                }
            }
            Statement::Return(ret) => match &ret.value {
                Some(value) => {
                    let reg = self.operand(value)?;
                    self.emit(abc(OpCode::Return, reg, 1, 0));
                }
                None => {
                    self.emit(abc(OpCode::Return, 0, 0, 0));
                }
            },
            Statement::If(statement) => self.if_statement(statement)?,
            Statement::Block(block) => self.block(BlockKind::Plain, block)?,
            Statement::Expression(expression) => match result {
                Some(result) => self.expression(expression, result)?,
                None => {
                    let reg = self.temp()?;
                    self.expression(expression, reg)?;
                }
            },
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
                (_, true, _) => self.fail(format!("import ast from '{path}' needs meowbyte slice G")),
                (_, false, _) if matches!(item, ImportItem::PositionalAlias { .. }) => {
                    self.fail(format!("positional imports from '{path}' need meowbyte slice G"))
                }
                _ => {
                    // The module runs once per session (cached by source
                    // identity); each item reads one of its exports.
                    let module = self.temp()?;
                    let specifier = self.constant(Constant::String(path.into()));
                    self.emit(abx(OpCode::ImportModule, module, specifier));
                    let export = self.key_constant(name)?;
                    self.emit(abc(OpCode::GetExport, reg, module, export));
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
        self.block(BlockKind::Plain, body)?;
        self.emit(abc(OpCode::Return, 0, 0, 0));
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
                    let k = self.key_constant(&field.name.0)?;
                    self.emit(abc(OpCode::SetField, table, k, reg));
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
            Expression::Component(_) => self.fail("component expressions need meowbyte slice G".into()),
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
                let k = self.key_constant(&key.0)?;
                self.emit(abc(OpCode::GetField, target, base, k));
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

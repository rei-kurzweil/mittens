#[path = "evaluator_scopes.rs"]
mod scopes;
#[path = "evaluator_signals.rs"]
mod signals;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use crate::ast::{
    BinOpKind, BlockStatement, ComponentExpression, ElseBranch, Expression, ImportItem, Statement,
    UnaryOpKind,
};
use crate::block_effect_analyzer::BlockEffectAnalyzer;
use crate::host::{
    CallbackHandle, ComponentHandle, Host, HostContext, HostError, HostErrorKind, HostRequest,
    HostResponse, TransportValue,
};
use crate::object::{
    Binding, CapturedEnv, CeChild, HeapHandle, MaterializedCE, MaterializedConstructor, MaterializedOperation,
    MaterializedProperty, Object, ObjectId, RuntimeClosure, Scope, Value,
};
use crate::runtime::{
    Catalog, ComponentBodyMode, ComponentNamePolicy, ComponentOperationIds, ComponentSpec,
    SignalDeclaration, ValueSignature, api_key,
};
use crate::{MeowMeowParser, MeowMeowTokenizer, SourceId, TypeTag};

#[derive(Debug, Clone, PartialEq)]
pub enum EvalError {
    Tokenize(String),
    Parse(String),
    Runtime(String),
    Host(HostError),
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tokenize(message) => write!(f, "tokenize error: {message}"),
            Self::Parse(message) => write!(f, "parse error: {message}"),
            Self::Runtime(message) => write!(f, "runtime error: {message}"),
            Self::Host(error) => write!(f, "host error: {error}"),
        }
    }
}

impl std::error::Error for EvalError {}

impl From<HostError> for EvalError {
    fn from(value: HostError) -> Self {
        Self::Host(value)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Evaluation {
    pub value: Option<Value>,
    pub emitted: Vec<MaterializedCE>,
}

enum Flow {
    Continue,
    Return(Value),
    Break,
    LoopContinue,
}

/// Host-neutral synchronous evaluator. All effects leave the language through
/// `Host::dispatch`; the evaluator never imports an engine type.
pub struct Evaluator<'a, H: Host> {
    host: &'a mut H,
    scopes: Vec<Scope>,
    emitted: Vec<MaterializedCE>,
    heap: HeapHandle,
    callbacks: HashMap<CallbackHandle, Value>,
    catalog: Option<Arc<Catalog>>,
    context: Option<&'a mut HostContext>,
    source_id: Option<SourceId>,
    module_cache: HashMap<SourceId, Value>,
    module_depth: usize,
    local_component_fields: HashMap<ComponentHandle, HashMap<String, Value>>,
}

impl<'a, H: Host> Evaluator<'a, H> {
    pub fn new(host: &'a mut H) -> Self {
        let mut root = Scope::new();
        root.insert("null".into(), Binding::new(Value::Null));
        Self {
            host,
            scopes: vec![root],
            emitted: Vec::new(),
            heap: HeapHandle::new(),
            callbacks: HashMap::new(),
            catalog: None,
            context: None,
            source_id: None,
            module_cache: HashMap::new(),
            module_depth: 0,
            local_component_fields: HashMap::new(),
        }
    }

    pub(crate) fn for_session(
        host: &'a mut H,
        scopes: Vec<Scope>,
        heap: HeapHandle,
        callbacks: HashMap<CallbackHandle, Value>,
        catalog: Arc<Catalog>,
        context: &'a mut HostContext,
        source_id: Option<SourceId>,
        module_cache: HashMap<SourceId, Value>,
    ) -> Self {
        Self {
            host,
            scopes,
            emitted: vec![],
            heap,
            callbacks,
            catalog: Some(catalog),
            context: Some(context),
            source_id,
            module_cache,
            module_depth: 0,
            local_component_fields: HashMap::new(),
        }
    }

    pub(crate) fn for_materialization(host: &'a mut H, catalog: Arc<Catalog>) -> Self {
        Self {
            host,
            scopes: vec![Scope::from([("null".into(), Binding::new(Value::Null))])],
            emitted: Vec::new(),
            heap: HeapHandle::new(),
            callbacks: HashMap::new(),
            catalog: Some(catalog),
            context: None,
            source_id: None,
            module_cache: HashMap::new(),
            module_depth: 0,
            local_component_fields: HashMap::new(),
        }
    }

    pub(crate) fn into_session_state(
        self,
    ) -> (
        Vec<Scope>,
        HashMap<CallbackHandle, Value>,
        HashMap<SourceId, Value>,
    ) {
        (self.scopes, self.callbacks, self.module_cache)
    }

    pub fn evaluate(&mut self, source: &str) -> Result<Evaluation, EvalError> {
        let statements = self.parse(source)?;
        self.hoist(&statements)?;
        let mut value = None;
        for statement in &statements {
            if let Statement::Expression(expression) = statement {
                let evaluated = self.eval_expr(expression)?;
                if let Value::ComponentExpr(tree) = evaluated {
                    let tree = *tree;
                    let response = self.emit_component(tree.clone())?;
                    value = Some(component_response(response, tree.component_type.clone())?);
                    self.emitted.push(tree);
                } else {
                    if let Value::ComponentObject { id, .. } = &evaluated {
                        self.dispatch(HostRequest::Attach {
                            parent: None,
                            child: *id,
                        })?;
                    }
                    value = Some(evaluated);
                }
            } else if let Flow::Return(returned) = self.eval_statement(statement)? {
                value = Some(returned);
                break;
            }
        }
        // The result goes to the host: plain data, like a request.
        let mut emitted = std::mem::take(&mut self.emitted);
        for tree in &mut emitted {
            tree.detach_values();
        }
        Ok(Evaluation {
            value: value.map(Value::detached),
            emitted,
        })
    }

    fn parse(&self, source: &str) -> Result<Vec<Statement>, EvalError> {
        let tokens = MeowMeowTokenizer::new(source)
            .tokenize()
            .map_err(|e| EvalError::Tokenize(located(source, e.span.start, &e.message)))?;
        let parser = if let Some(catalog) = &self.catalog {
            match catalog.component_name_policy {
                ComponentNamePolicy::OpenUppercase => {
                    MeowMeowParser::with_open_component_names_namespaces_and_static_apis(
                        tokens,
                        catalog.components.keys().cloned(),
                        catalog.parser_namespaces(),
                        catalog.static_component_api_paths(),
                    )
                }
                ComponentNamePolicy::StrictRegistered => {
                    MeowMeowParser::with_component_names_namespaces_and_static_apis(
                        tokens,
                        catalog.components.keys().cloned(),
                        catalog.parser_namespaces(),
                        catalog.static_component_api_paths(),
                    )
                }
            }
        } else {
            MeowMeowParser::new(tokens)
        };
        parser
            .parse_program()
            .map_err(|e| EvalError::Parse(located(source, e.span.start, &e.message)))
    }

    fn eval_block(&mut self, block: &BlockStatement) -> Result<Flow, EvalError> {
        self.scopes.push(Scope::new());
        let result = (|| {
            self.hoist(&block.statements)?;
            for statement in &block.statements {
                let flow = self.eval_statement(statement)?;
                if !matches!(flow, Flow::Continue) {
                    return Ok(flow);
                }
            }
            Ok(Flow::Continue)
        })();
        self.scopes.pop();
        result
    }

    fn eval_statement(&mut self, statement: &Statement) -> Result<Flow, EvalError> {
        match statement {
            Statement::Assignment(assignment) => {
                // Hoisting already created the block's functions.
                if matches!(assignment.value, Expression::Function { .. })
                    && self
                        .scopes
                        .last()
                        .and_then(|scope| scope.get(&assignment.name.0))
                        .is_some_and(Binding::is_initialized)
                {
                    return Ok(Flow::Continue);
                }
                let value = self.eval_expr(&assignment.value)?;
                let value = self.register_live_component_value(value)?;
                self.define(&assignment.name.0, value);
                Ok(Flow::Continue)
            }
            Statement::Reassign {
                target: Expression::Identifier(name),
                value,
            } => {
                let value = self.eval_expr(value)?;
                let value = self.register_live_component_value(value)?;
                if let Some(binding) = self.binding(&name.0) {
                    binding.set(value);
                    return Ok(Flow::Continue);
                }
                Err(EvalError::Runtime(format!(
                    "reassignment: '{}' is not defined",
                    name.0
                )))
            }
            Statement::Reassign {
                target: Expression::Index { base, index },
                value,
            } => {
                let base = self.eval_expr(base)?;
                let index = self.eval_expr(index)?;
                let value = self.eval_expr(value)?;
                let value = self.register_live_component_value(value)?;
                // `xs[i] = v` writes through the shared array.
                if let (Value::Object(id), Value::Number(i)) = (&base, &index)
                    && id.is_array()
                {
                    let i = *i;
                    return id
                        .with_array_mut(|items| {
                            if i < 0.0 || i.fract() != 0.0 || i as usize >= items.len() {
                                return Err(EvalError::Runtime(format!(
                                    "array index {i} out of range for {} items",
                                    items.len()
                                )));
                            }
                            items[i as usize] = value;
                            Ok(Flow::Continue)
                        })
                        .unwrap_or_else(|| Err(EvalError::Runtime("not an array".into())));
                }
                let key = match index {
                    Value::String(key) | Value::Identifier(key) => key,
                    _ => return Err(EvalError::Runtime("table key must be a string".into())),
                };
                match base {
                    Value::Object(id) => id
                        .with_map_mut(|map| map.insert(key, value))
                        .ok_or_else(|| EvalError::Runtime("stale table reference".into()))
                        .map(|_| Flow::Continue),
                    _ => Err(EvalError::Runtime(
                        "index reassignment requires a table".into(),
                    )),
                }
            }
            Statement::Reassign {
                target:
                    Expression::BinaryOp {
                        op: BinOpKind::Dot,
                        lhs,
                        rhs,
                    },
                value,
            } => {
                let base = self.eval_expr(lhs)?;
                let key = match rhs.as_ref() {
                    Expression::Identifier(key) => key.0.clone(),
                    _ => {
                        return Err(EvalError::Runtime(
                            "table field must be an identifier".into(),
                        ));
                    }
                };
                let value = self.eval_expr(value)?;
                let value = self.register_live_component_value(value)?;
                match base {
                    Value::Object(id) => id
                        .with_map_mut(|map| map.insert(key, value))
                        .ok_or_else(|| EvalError::Runtime("stale table reference".into()))
                        .map(|_| Flow::Continue),
                    Value::ComponentObject { id, .. } => {
                        self.set_component_field(id, key, value)?;
                        Ok(Flow::Continue)
                    }
                    _ => Err(EvalError::Runtime(
                        "field reassignment requires a table".into(),
                    )),
                }
            }
            Statement::Reassign { .. } => {
                Err(EvalError::Runtime("unsupported reassignment target".into()))
            }
            Statement::Return(value) => Ok(Flow::Return(match &value.value {
                Some(expression) => self.eval_expr(expression)?,
                None => Value::Null,
            })),
            Statement::Expression(expression) => {
                let value = self.eval_expr(expression)?;
                if let Value::ComponentExpr(tree) = value {
                    let tree = *tree;
                    if self.module_depth == 0 {
                        self.emit_component(tree.clone())?;
                    }
                    self.emitted.push(tree);
                } else if let Value::ComponentObject { id, .. } = value {
                    self.dispatch(HostRequest::Attach {
                        parent: None,
                        child: id,
                    })?;
                }
                Ok(Flow::Continue)
            }
            Statement::Block(block) => self.eval_block(block),
            Statement::If(statement) => {
                if truthy(&self.eval_expr(&statement.condition)?) {
                    self.eval_block(&statement.then_branch)
                } else if let Some(branch) = &statement.else_branch {
                    match branch {
                        ElseBranch::Block(block) => self.eval_block(block),
                        ElseBranch::If(nested) => {
                            self.eval_statement(&Statement::If((**nested).clone()))
                        }
                    }
                } else {
                    Ok(Flow::Continue)
                }
            }
            Statement::ForIn {
                binding,
                iterable,
                body,
            } => {
                // Iterates a copy: changes to the array during the loop
                // don't change which items it visits.
                let iterated = self.eval_expr(iterable)?;
                let values = match iterated.array_items() {
                    Some(values) => values,
                    None => {
                        let other = iterated;
                        return Err(EvalError::Runtime(format!(
                            "for/in expected array, got {other:?}"
                        )));
                    }
                };
                for value in values {
                    // A fresh variable per iteration: closures made in the
                    // body keep their own.
                    self.push_scope([(binding.0.clone(), value)]);
                    let flow = self.eval_block(body);
                    self.scopes.pop();
                    let flow = flow?;
                    match flow {
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
                Ok(Flow::Continue)
            }
            Statement::While { condition, body } => {
                while truthy(&self.eval_expr(condition)?) {
                    match self.eval_block(body)? {
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
                Ok(Flow::Continue)
            }
            Statement::Break => Ok(Flow::Break),
            Statement::Continue => Ok(Flow::LoopContinue),
            Statement::Import { ast, items, path } => self.eval_import(*ast, items, path),
        }
    }

    fn eval_import(
        &mut self,
        ast: bool,
        items: &[ImportItem],
        specifier: &str,
    ) -> Result<Flow, EvalError> {
        // This module belongs to the language, not a host filesystem or source
        // loader. Primitive identities need no session-local allocation/cache.
        if specifier == "types" {
            return self.eval_type_import(ast, items);
        }
        let response = self.dispatch(HostRequest::LoadSource {
            importer: self.source_id.clone(),
            specifier: specifier.into(),
        })?;
        let HostResponse::Source(loaded) = response else {
            return Err(EvalError::Host(HostError {
                kind: HostErrorKind::InvalidRequest,
                operation: "load_source".into(),
                message: "host returned a non-source response".into(),
            }));
        };
        let mut module = if let Some(module) = self.module_cache.get(&loaded.identity).cloned() {
            module
        } else {
            let identity = loaded.identity.clone();
            let module = self.eval_module_source(&loaded.source, identity.clone())?;
            self.module_cache.insert(identity, module.clone());
            module
        };
        let Value::Module {
            named,
            ast_named,
            sequence,
            live_sequence,
            ..
        } = &module
        else {
            unreachable!("module cache contains only module values")
        };
        let mut live_sequence_updates = Vec::new();
        for item in items {
            let (local, value) = match item {
                ImportItem::Named(name) => (
                    name.0.clone(),
                    if ast {
                        ast_named
                            .get(&name.0)
                            .cloned()
                            .map(|tree| Value::ComponentExpr(Box::new(tree)))
                    } else {
                        named.get(&name.0).cloned()
                    },
                ),
                ImportItem::NamedAlias { name, alias } => (
                    alias.0.clone(),
                    if ast {
                        ast_named
                            .get(&name.0)
                            .cloned()
                            .map(|tree| Value::ComponentExpr(Box::new(tree)))
                    } else {
                        named.get(&name.0).cloned()
                    },
                ),
                ImportItem::PositionalAlias { index, alias } => (
                    alias.0.clone(),
                    if ast {
                        sequence
                            .get(*index)
                            .cloned()
                            .map(|tree| Value::ComponentExpr(Box::new(tree)))
                    } else {
                        live_sequence.get(index).cloned().or_else(|| {
                            sequence
                                .get(*index)
                                .cloned()
                                .map(|tree| Value::ComponentExpr(Box::new(tree)))
                        })
                    },
                ),
            };
            let value = value.ok_or_else(|| {
                if ast {
                    EvalError::Runtime(format!(
                        "import ast item '{local}' from '{specifier}' is not a component template"
                    ))
                } else {
                    EvalError::Runtime(format!(
                        "import item for '{local}' is unavailable from '{specifier}'"
                    ))
                }
            })?;
            let value = if ast {
                match value {
                    Value::ComponentExpr(_) => value,
                    other => {
                        return Err(EvalError::Runtime(format!(
                            "import ast item '{local}' from '{specifier}' is not a component template (got {other:?})"
                        )));
                    }
                }
            } else {
                // Ordinary imports are live. Module assignment already registered
                // named component exports; positional roots are cached below.
                let value = self.register_live_component_value(value)?;
                if let ImportItem::PositionalAlias { index, .. } = item {
                    live_sequence_updates.push((*index, value.clone()));
                }
                value
            };
            self.define(&local, value);
        }
        if !live_sequence_updates.is_empty() {
            if let Value::Module { live_sequence, .. } = &mut module {
                for (index, value) in live_sequence_updates {
                    live_sequence.insert(index, value);
                }
            }
            self.module_cache.insert(loaded.identity, module);
        }
        Ok(Flow::Continue)
    }

    fn eval_type_import(&mut self, ast: bool, items: &[ImportItem]) -> Result<Flow, EvalError> {
        if ast {
            return Err(EvalError::Runtime(
                "the 'types' module exports type tags, not component templates; use import without ast"
                    .into(),
            ));
        }
        // Validate all imports before introducing bindings, including aliases.
        let bindings = items
            .iter()
            .map(|item| {
                let (name, local) = match item {
                    ImportItem::Named(name) => (&name.0, &name.0),
                    ImportItem::NamedAlias { name, alias } => (&name.0, &alias.0),
                    ImportItem::PositionalAlias { .. } => {
                        return Err(EvalError::Runtime(
                            "the 'types' module has only named exports; use import { f32 } from \"types\""
                                .into(),
                        ));
                    }
                };
                let tag = TypeTag::from_name(name).ok_or_else(|| {
                    EvalError::Runtime(format!(
                        "unknown type tag '{name}' in 'types'; available exports: f32, vec2, vec3, vec4, str, cube"
                    ))
                })?;
                Ok((local.clone(), Value::TypeTag(tag)))
            })
            .collect::<Result<Vec<_>, EvalError>>()?;
        for (local, value) in bindings {
            self.define(&local, value);
        }
        Ok(Flow::Continue)
    }

    fn eval_module_source(&mut self, source: &str, identity: SourceId) -> Result<Value, EvalError> {
        let statements = self.parse(source).map_err(|error| match error {
            EvalError::Parse(message) => EvalError::Parse(format!("in {}: {message}", identity.as_str())),
            EvalError::Tokenize(message) => {
                EvalError::Tokenize(format!("in {}: {message}", identity.as_str()))
            }
            other => other,
        })?;
        let previous_source = self.source_id.replace(identity);
        self.module_depth += 1;
        self.scopes.push(Scope::new());
        let emitted_start = self.emitted.len();
        let result = (|| {
            self.hoist(&statements)?;
            let mut named = HashMap::new();
            let mut ast_named = HashMap::new();
            for statement in &statements {
                if let Statement::Assignment(assignment) = statement
                    && assignment.exported
                {
                    // Hoisting already created exported functions.
                    let raw = match self.lookup(&assignment.name.0) {
                        Some(function @ Value::Function { .. })
                            if matches!(assignment.value, Expression::Function { .. }) =>
                        {
                            function
                        }
                        _ => self.eval_expr(&assignment.value)?,
                    };
                    if let Value::ComponentExpr(tree) = &raw {
                        ast_named.insert(assignment.name.0.clone(), (**tree).clone());
                    }
                    let value = self.register_live_component_value(raw)?;
                    self.define(&assignment.name.0, value.clone());
                    named.insert(assignment.name.0.clone(), value);
                } else {
                    self.eval_statement(statement)?;
                }
            }
            let sequence = self.emitted.split_off(emitted_start);
            Ok(Value::Module {
                named,
                ast_named,
                sequence,
                live_sequence: HashMap::new(),
                heap: self.heap.clone(),
            })
        })();
        if result.is_err() {
            self.emitted.truncate(emitted_start);
        }
        self.scopes.pop();
        self.module_depth -= 1;
        self.source_id = previous_source;
        result
    }

    fn eval_expr(&mut self, expression: &Expression) -> Result<Value, EvalError> {
        match expression {
            Expression::String(value) => Ok(Value::String(value.clone())),
            Expression::Number(value) => Ok(Value::Number(*value)),
            Expression::Dimension(value, unit) => Ok(Value::Dimension {
                value: *value,
                unit: *unit,
            }),
            Expression::Bool(value) => Ok(Value::Bool(*value)),
            Expression::Null => Ok(Value::Null),
            Expression::Identifier(name) => self
                .lookup(&name.0)
                .or_else(|| Some(Value::Identifier(name.0.clone())))
                .ok_or_else(|| EvalError::Runtime(format!("unknown identifier '{}'", name.0))),
            Expression::Array(items) => items
                .iter()
                .map(|item| self.eval_expr(item))
                .collect::<Result<Vec<_>, _>>()
                .map(|items| Value::Object(ObjectId::array(items))),
            Expression::Table(fields) => {
                let map = fields
                    .iter()
                    .map(|field| Ok((field.name.0.clone(), self.eval_expr(&field.value)?)))
                    .collect::<Result<HashMap<_, _>, EvalError>>()?;
                Ok(Value::Object(self.heap.alloc(Object::Map(map))))
            }
            Expression::Type(ty) => self.eval_type(ty),
            Expression::Index { base, index } => self.eval_index(base, index),
            Expression::UnaryOp { op, operand } => {
                let value = self.eval_expr(operand)?;
                match (op, value) {
                    (UnaryOpKind::Neg, Value::Number(value)) => Ok(Value::Number(-value)),
                    (UnaryOpKind::Neg, Value::Dimension { value, unit }) => {
                        Ok(Value::Dimension { value: -value, unit })
                    }
                    (UnaryOpKind::Not, value) => Ok(Value::Bool(!truthy(&value))),
                    _ => Err(EvalError::Runtime("invalid unary operand".into())),
                }
            }
            Expression::BinaryOp { op, lhs, rhs } => self.eval_binary(op, lhs, rhs),
            Expression::Function { params, body, .. } => {
                let params: Vec<String> = params.iter().map(|p| p.0.clone()).collect();
                let captured_env = self.capture(&params, body);
                Ok(Value::Function {
                    params,
                    body: Arc::new(body.clone()),
                    captured_env,
                    heap: self.heap.clone(),
                })
            }
            Expression::Call(call) => self.eval_call(&call.callee, &call.args),
            Expression::Component(component) => self
                .materialize(component)
                .map(|tree| Value::ComponentExpr(Box::new(tree))),
        }
    }

    fn eval_index(&mut self, base: &Expression, index: &Expression) -> Result<Value, EvalError> {
        let base = self.eval_expr(base)?;
        let index = self.eval_expr(index)?;
        self.index_value(base, index)
    }

    /// `base[index]`; on a component, a string key reads one of its script
    /// fields (`component["key"]`, null when unset), as the VM does.
    fn index_value(&self, base: Value, index: Value) -> Result<Value, EvalError> {
        if let (Value::ComponentObject { id, .. }, Value::String(key) | Value::Identifier(key)) =
            (&base, &index)
        {
            return Ok(self.component_field(*id, key).unwrap_or(Value::Null));
        }
        index_value(base, index)
    }

    /// `receiver.push(value)` on an array appends in place when `receiver`
    /// names a variable or a table entry, so the array isn't copied, and
    /// returns the new length. Any other array, such as a literal, is pushed
    /// as a temporary. A receiver that isn't an array comes back evaluated for
    /// ordinary method dispatch, so a table's own `push` field still works.
    fn push_to_array(&mut self, receiver: &Expression, args: &[Value]) -> Result<Pushed, EvalError> {
        match self.push_in_place(receiver, args)? {
            Pushed::Receiver(Value::Object(id)) if id.is_array() => id
                .with_array_mut(|items| push_value(items, args))
                .expect("checked is_array")
                .map(Pushed::Length),
            Pushed::Receiver(Value::Array(mut items)) => {
                push_value(&mut items, args).map(Pushed::Length)
            }
            pushed => Ok(pushed),
        }
    }

    fn push_in_place(&mut self, receiver: &Expression, args: &[Value]) -> Result<Pushed, EvalError> {
        match receiver {
            Expression::Identifier(name) => {
                if let Some(binding) = self.binding(&name.0) {
                    let pushed = binding.with_value_mut(|slot| match slot {
                        Value::Array(items) => Some(push_value(items, args)),
                        _ => None,
                    });
                    if let Some(Some(length)) = pushed {
                        return length.map(Pushed::Length);
                    }
                }
                self.eval_expr(receiver).map(Pushed::Receiver)
            }
            Expression::BinaryOp {
                op: BinOpKind::Dot,
                lhs,
                rhs,
            } => {
                let Expression::Identifier(key) = rhs.as_ref() else {
                    return self.eval_expr(receiver).map(Pushed::Receiver);
                };
                let base = self.eval_expr(lhs)?;
                if let Some(length) = push_to_entry(&base, &key.0, args)? {
                    return Ok(Pushed::Length(length));
                }
                self.field_value(base, &key.0).map(Pushed::Receiver)
            }
            Expression::Index { base, index } => {
                let base = self.eval_expr(base)?;
                let index = self.eval_expr(index)?;
                if let Value::String(key) | Value::Identifier(key) = &index {
                    if let Some(length) = push_to_entry(&base, key, args)? {
                        return Ok(Pushed::Length(length));
                    }
                }
                self.index_value(base, index).map(Pushed::Receiver)
            }
            _ => self.eval_expr(receiver).map(Pushed::Receiver),
        }
    }

    fn eval_binary(
        &mut self,
        op: &BinOpKind,
        lhs: &Expression,
        rhs: &Expression,
    ) -> Result<Value, EvalError> {
        if matches!(op, BinOpKind::And) {
            let lhs = self.eval_expr(lhs)?;
            return if truthy(&lhs) {
                self.eval_expr(rhs)
            } else {
                Ok(lhs)
            };
        }
        if matches!(op, BinOpKind::Or) {
            let lhs = self.eval_expr(lhs)?;
            return if truthy(&lhs) {
                Ok(lhs)
            } else {
                self.eval_expr(rhs)
            };
        }
        if matches!(op, BinOpKind::Query) {
            let scope = match self.eval_expr(lhs)? {
                Value::ComponentObject { id, .. } => Some(id),
                Value::Identifier(name) if name == "__mms_world__" || name == "world" => None,
                _ => None,
            };
            let selector = match self.eval_expr(rhs)? {
                Value::String(s) => s,
                other => value_text(&other),
            };
            return match self.dispatch(HostRequest::Query {
                selector,
                scope,
                multiple: false,
            })? {
                HostResponse::Component {
                    handle,
                    component_type,
                } => Ok(Value::ComponentObject {
                    id: handle,
                    component_type,
                }),
                HostResponse::Value(value) => Ok(value),
                HostResponse::Unit => Ok(Value::Null),
                HostResponse::Components(_) => Err(EvalError::Runtime(
                    "query returned multiple components".into(),
                )),
                HostResponse::Transport(value) => transport_to_value(value),
                HostResponse::Source(_) => Err(EvalError::Host(HostError {
                    kind: HostErrorKind::InvalidRequest,
                    operation: "query".into(),
                    message: "host returned source data for a query".into(),
                })),
            };
        }
        if matches!(op, BinOpKind::Dot) {
            let lhs = self.eval_expr(lhs)?;
            let key = match rhs {
                Expression::Identifier(key) => &key.0,
                _ => {
                    return Err(EvalError::Runtime(
                        "table field must be an identifier".into(),
                    ));
                }
            };
            return self.field_value(lhs, key);
        }
        let lhs = self.eval_expr(lhs)?;
        let rhs = self.eval_expr(rhs)?;
        binary_values(op, lhs, rhs)
    }

    /// `base.key` for an already evaluated `base`.
    fn field_value(&mut self, base: Value, key: &str) -> Result<Value, EvalError> {
        match base {
            Value::Identifier(name) if name == "Math" => match key {
                "pi" => Ok(Value::Number(std::f64::consts::PI)),
                "tau" => Ok(Value::Number(std::f64::consts::TAU)),
                "e" => Ok(Value::Number(std::f64::consts::E)),
                _ => Err(EvalError::Runtime(format!("unknown Math constant '{key}'"))),
            },
            Value::Identifier(namespace)
                if self
                    .catalog
                    .as_ref()
                    .is_some_and(|catalog| catalog.has_namespace(&namespace)) =>
            {
                let child = format!("{namespace}.{key}");
                if self
                    .catalog
                    .as_ref()
                    .is_some_and(|catalog| catalog.has_namespace(&child))
                {
                    Ok(Value::Identifier(child))
                } else {
                    Err(EvalError::Runtime(format!(
                        "unknown namespace table entry '{child}'"
                    )))
                }
            }
            Value::Map(values) => Ok(values.get(key).cloned().unwrap_or(Value::Null)),
            Value::RecordType(ty) => Ok(ty
                .0
                .get(key)
                .copied()
                .map(Value::TypeTag)
                .unwrap_or(Value::Null)),
            Value::Object(id) => id
                .with_map(|values| values.get(key).cloned().unwrap_or(Value::Null))
                .ok_or_else(|| EvalError::Runtime("stale table reference".into())),
            Value::ComponentObject { id, .. } => {
                self.validate_field_receiver(id)?;
                Ok(self.component_field(id, key).unwrap_or(Value::Null))
            }
            other => Err(EvalError::Runtime(format!(
                "field access requires a table; receiver was {other:?}"
            ))),
        }
    }

    fn eval_call(&mut self, callee: &Expression, args: &[Expression]) -> Result<Value, EvalError> {
        let mut args = args
            .iter()
            .map(|arg| self.eval_expr(arg))
            .collect::<Result<Vec<_>, _>>()?;
        if let Expression::Identifier(name) = callee {
            match name.0.as_str() {
                "range" => return range(&args),
                "print" => {
                    let text = args.first().map(print_text).unwrap_or_else(|| "null".into());
                    println!("[mms] {text}");
                    return Ok(Value::Null);
                }
                "assert" => {
                    if args.first().is_some_and(truthy) {
                        return Ok(Value::Null);
                    }
                    let message = args.get(1).map(print_text).unwrap_or_else(|| "assertion failed".into());
                    return Err(EvalError::Runtime(format!("assert failed: {message}")));
                }
                "is_string" => {
                    let [value] = args.as_slice() else {
                        return Err(EvalError::Runtime(
                            "is_string expects exactly one argument".into(),
                        ));
                    };
                    return Ok(Value::Bool(matches!(value, Value::String(_))));
                }
                "byte_len" => {
                    let [Value::String(value)] = args.as_slice() else {
                        return Err(EvalError::Runtime("byte_len expects one string".into()));
                    };
                    return Ok(Value::Number(value.len() as f64));
                }
                "len" => {
                    return Ok(Value::Number(match args.first() {
                        Some(Value::Array(v)) => v.len(),
                        Some(Value::String(v)) => v.chars().count(),
                        Some(Value::Map(v)) => v.len(),
                        Some(Value::Object(id)) => id
                            .with_map(|v| v.len())
                            .or_else(|| id.with_array(|v| v.len()))
                            .unwrap_or(0),
                        _ => 0,
                    } as f64));
                }
                "query" | "query_all" => {
                    let selector = match args.first() {
                        Some(Value::String(s)) => s.clone(),
                        _ => {
                            return Err(EvalError::Runtime(
                                "query expects a selector string".into(),
                            ));
                        }
                    };
                    return self.host_query(selector, None, name.0 == "query_all");
                }
                "on" => return self.register_signal_handler(&args, false),
                "on_global" => return self.register_signal_handler(&args, true),
                _ => {}
            }
            if let Some(Value::Function {
                params,
                body,
                captured_env,
                ..
            }) = self.lookup(&name.0)
            {
                let result =
                    self.with_closure_env(&captured_env, params, &args, |this| this.eval_block(&body));
                return match result? {
                    // A direct factory return is still a live value at the
                    // call boundary.  Promote it here so callbacks capture a
                    // ComponentObject rather than a stale deferred template.
                    Flow::Return(v) => self.register_live_component_value(v),
                    _ => Ok(Value::Null),
                };
            }
        }
        if let Expression::BinaryOp {
            op: BinOpKind::Dot,
            lhs,
            rhs,
        } = callee
        {
            let method = match rhs.as_ref() {
                Expression::Identifier(name) => name.0.clone(),
                _ => return Err(EvalError::Runtime("invalid method name".into())),
            };
            let receiver = if method == "push" {
                match self.push_to_array(lhs, &args)? {
                    Pushed::Length(length) => return Ok(length),
                    Pushed::Receiver(receiver) => receiver,
                }
            } else {
                self.eval_expr(lhs)?
            };
            return match receiver {
                Value::EventBinding(callback) => {
                    self.event_binding_method(callback, &method, &args)
                }
                Value::ComponentObject { id, component_type } => {
                    if let Some(callback) = self.component_field(id, &method) {
                        self.validate_field_receiver(id)?;
                        return self.invoke_value(callback, args);
                    }
                    if !matches!(method.as_str(), "query" | "query_all")
                        && self.catalog.as_ref().is_some_and(|catalog| {
                            !catalog
                                .components
                                .get(&component_type.to_lowercase())
                                .is_some_and(|spec| spec.methods.contains_key(&method))
                        })
                    {
                        // Cleanup may already have retired a deleted receiver's
                        // fields. Preserve stale/foreign errors before reporting
                        // a missing callable on an otherwise live component.
                        self.validate_field_receiver(id)?;
                        return Err(EvalError::Runtime(format!(
                            "component field or method '{method}' is missing"
                        )));
                    }
                    if matches!(method.as_str(), "query" | "query_all") {
                        let selector = match args.first() {
                            Some(Value::String(selector)) => selector.clone(),
                            _ => {
                                return Err(EvalError::Runtime(format!(
                                    "{method} expects a selector string"
                                )));
                            }
                        };
                        if args.len() != 1 {
                            return Err(EvalError::Runtime(format!(
                                "{method} expects exactly one selector argument"
                            )));
                        }
                        return self.host_query(selector, Some(id), method == "query_all");
                    }
                    let operation_id = if let Some(catalog) = &self.catalog {
                        let spec = catalog
                            .components
                            .get(&component_type.to_lowercase())
                            .ok_or_else(|| {
                                unknown(
                                    "component",
                                    &component_type,
                                    catalog.components.keys().map(String::as_str),
                                )
                            })?;
                        let signature = spec.methods.get(&method).ok_or_else(|| {
                            unknown(
                                "component method",
                                &method,
                                spec.methods.keys().map(String::as_str),
                            )
                        })?;
                        validate_args(&format!("{component_type}.{method}"), signature, &mut args)?;
                        catalog
                            .component_operations
                            .get(&component_type.to_lowercase())
                            .and_then(|operations| {
                                operations.methods.get(&method.to_lowercase()).copied()
                            })
                    } else {
                        None
                    };
                    let request = if let Some(operation_id) = operation_id {
                        HostRequest::InvokeComponentMethod {
                            operation_id,
                            component: id,
                            args,
                        }
                    } else {
                        HostRequest::InvokeComponentMethodByName {
                            component: id,
                            component_type,
                            method,
                            args,
                        }
                    };
                    match self.dispatch(request)? {
                        HostResponse::Value(value) => Ok(value),
                        HostResponse::Unit => Ok(Value::Null),
                        HostResponse::Transport(value) => transport_to_value(value),
                        response => component_response(response, "Component".into()),
                    }
                }
                Value::Map(map) => {
                    let callback = map.get(&method).cloned().unwrap_or(Value::Null);
                    self.invoke_value(callback, args)
                }
                Value::Object(id) => {
                    // Release the table lock before invoking a closure: it may
                    // read or mutate the same table through its captured state.
                    let callback = id
                        .with_map(|map| map.get(&method).cloned().unwrap_or(Value::Null))
                        .ok_or_else(|| EvalError::Runtime("stale table reference".into()))?;
                    self.invoke_value(callback, args)
                }
                Value::Identifier(name) if name == "Math" => math(&method, &args),
                Value::Identifier(namespace)
                    if self
                        .catalog
                        .as_ref()
                        .is_some_and(|c| c.has_namespace(&namespace)) =>
                {
                    self.call_api(Some(&namespace), &method, args)
                }
                Value::Identifier(name) if self.catalog.is_some() => {
                    let catalog = self.catalog.as_ref().unwrap();
                    let suggestion = catalog.components.keys().min_by_key(|candidate| {
                        edit_distance(&candidate.to_lowercase(), &name.to_lowercase())
                    });
                    let suffix = suggestion.map_or(String::new(), |candidate| {
                        format!("; did you mean '{candidate}'?")
                    });
                    Err(EvalError::Runtime(format!(
                        "unknown component or namespace '{name}'{suffix}"
                    )))
                }
                other => Err(EvalError::Runtime(format!(
                    "cannot call method '{method}' on {other:?}"
                ))),
            };
        }
        if let Expression::Identifier(name) = callee {
            if self
                .catalog
                .as_ref()
                .is_some_and(|c| c.apis.contains_key(&api_key(None, &name.0)))
            {
                return self.call_api(None, &name.0, args);
            }
        }
        Err(EvalError::Runtime(format!(
            "value is not callable: {callee:?}"
        )))
    }

    /// In a session, a component expression assigned to a binding denotes one
    /// detached, uninitialized live component. A later component body can
    /// splice that exact handle through `CeChild::Attach`.
    fn register_live_component_value(&mut self, value: Value) -> Result<Value, EvalError> {
        let Value::ComponentExpr(tree) = value else {
            return Ok(value);
        };
        if self.context.is_none() {
            return Ok(Value::ComponentExpr(tree));
        }
        let component_type = tree.component_type.clone();
        component_response(
            self.dispatch(HostRequest::RegisterComponent { tree: *tree })?,
            component_type,
        )
    }

    pub(crate) fn materialize(
        &mut self,
        component: &ComponentExpression,
    ) -> Result<MaterializedCE, EvalError> {
        let component_spec = self
            .catalog
            .as_ref()
            .and_then(|catalog| {
                catalog
                    .components
                    .get(&component.component_type.0.to_lowercase())
            })
            .cloned();
        let mut constructors = Vec::new();
        for (call_index, constructor) in component.constructors.iter().enumerate() {
            let signature = component_spec.as_ref().and_then(|spec| {
                if call_index == 0 {
                    spec.constructors.get(&constructor.method.0)
                } else {
                    spec.builder_calls.get(&constructor.method.0)
                }
            });
            constructors.push((
                constructor.method.0.clone(),
                constructor
                    .args
                    .iter()
                    .enumerate()
                    .map(|(index, arg)| {
                        let value = self.eval_expr(arg)?;
                        if signature.and_then(|signature| signature.arguments.get(index))
                            == Some(&crate::ValueType::Component)
                        {
                            // A component-typed reference accepts an inline construction
                            // with the same detached live identity as a let binding.
                            self.register_live_component_value(value)
                        } else {
                            Ok(value)
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            ));
        }
        let first = constructors.first().cloned();
        let component_key = component.component_type.0.to_lowercase();
        let operations = self
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.component_operations.get(&component_key).cloned());
        let body_mode = component_spec
            .as_deref()
            .map_or(ComponentBodyMode::Standard, |spec| spec.body_mode);
        let mut tree = MaterializedCE {
            component_type: self.catalog.as_ref().map_or_else(
                || component.component_type.0.clone(),
                |catalog| {
                    catalog
                        .components
                        .get(&component.component_type.0.to_lowercase())
                        .map(|spec| spec.name.clone())
                        .unwrap_or_else(|| component.component_type.0.clone())
                },
            ),
            component_property_assignment_only: body_mode == ComponentBodyMode::PropsOnly,
            constructor: first.map_or_else(
                || MaterializedConstructor {
                    name: None,
                    operation_id: operations.as_ref().and_then(|ids| ids.default_constructor),
                    arguments: Vec::new(),
                },
                |(name, arguments)| MaterializedConstructor {
                    operation_id: operations
                        .as_ref()
                        .and_then(|ids| ids.constructors.get(&name.to_lowercase()).copied()),
                    name: Some(name),
                    arguments,
                },
            ),
            initializer_calls: constructors
                .into_iter()
                .skip(1)
                .map(|(name, arguments)| MaterializedOperation {
                    operation_id: operations
                        .as_ref()
                        .and_then(|ids| ids.builder_calls.get(&name.to_lowercase()).copied()),
                    name,
                    arguments,
                })
                .collect(),
            properties: Vec::new(),
            positionals: Vec::new(),
            deferred_block: None,
            deferred_callback: None,
            deferred_callback_effect_profile: None,
            children: Vec::new(),
        };
        if body_mode == ComponentBodyMode::Deferred {
            let analysis = BlockEffectAnalyzer::analyze_keyframe_block(&component.body);
            let effect_profile = crate::KeyframeEffectProfile::from(&analysis);
            let closure = RuntimeClosure {
                body: component.body.clone(),
                captured_env: self.capture(&[], &component.body),
                heap: self.heap.clone(),
                analysis: Some(analysis),
            };
            if let Some(context) = self.context.as_deref_mut() {
                let callback = context.allocate_callback();
                self.callbacks.insert(
                    callback,
                    Value::Function {
                        params: Vec::new(),
                        body: Arc::new(closure.body),
                        captured_env: closure.captured_env,
                        heap: closure.heap,
                    },
                );
                tree.deferred_callback = Some(crate::SessionCallbackRef {
                    session: context.session_handle(),
                    callback,
                });
                tree.deferred_callback_effect_profile = Some(effect_profile);
            } else {
                tree.deferred_block = Some(closure);
            }
        } else {
            let flow = self.eval_component_body_block(
                &component.body,
                &mut tree,
                operations.as_deref(),
                component_spec.as_deref(),
                body_mode,
            )?;
            if matches!(flow, Flow::Break | Flow::LoopContinue) {
                return Err(EvalError::Runtime(
                    "break or continue used outside a component-body loop".into(),
                ));
            }
        }
        if let Some(catalog) = &self.catalog {
            let spec = catalog
                .components
                .get(&component.component_type.0.to_lowercase())
                .cloned();
            let Some(spec) = spec else {
                if catalog.component_name_policy == ComponentNamePolicy::OpenUppercase {
                    return Ok(tree);
                }
                return Err(unknown(
                    "component",
                    &component.component_type.0,
                    catalog.components.keys().map(String::as_str),
                ));
            };
            if let Some(name) = &tree.constructor.name {
                let signature = spec.constructors.get(name).ok_or_else(|| {
                    unknown(
                        "constructor",
                        name,
                        spec.constructors.keys().map(String::as_str),
                    )
                })?;
                validate_args(
                    &format!("{}.{}", spec.name, name),
                    signature,
                    &mut tree.constructor.arguments,
                )?;
            }
            for call in &mut tree.initializer_calls {
                let signature = spec.builder_calls.get(&call.name).ok_or_else(|| {
                    unknown(
                        "builder call",
                        &call.name,
                        spec.builder_calls.keys().map(String::as_str),
                    )
                })?;
                validate_args(
                    &format!("{}.{}", spec.name, call.name),
                    signature,
                    &mut call.arguments,
                )?;
            }
            for property in &tree.properties {
                let Some(ty) = spec.properties.get(&property.name) else {
                    // Props-only bodies (`Data`) hold open-ended fields.
                    if spec.body_mode == ComponentBodyMode::PropsOnly {
                        continue;
                    }
                    return Err(unknown(
                        "property",
                        &property.name,
                        spec.properties.keys().map(String::as_str),
                    ));
                };
                if !ty.accepts(&property.value) {
                    return Err(EvalError::Runtime(format!(
                        "property '{}.{}' has the wrong value type",
                        spec.name, property.name
                    )));
                }
            }
            for (index, value) in tree.positionals.iter().enumerate() {
                let Some(ty) = spec.positional.get(index) else {
                    return Err(EvalError::Runtime(format!(
                        "component '{}' does not accept positional value {}",
                        spec.name,
                        index + 1
                    )));
                };
                if !ty.accepts(value) {
                    return Err(EvalError::Runtime(format!(
                        "positional value {} for '{}' has the wrong type",
                        index + 1,
                        spec.name
                    )));
                }
            }
        }
        Ok(tree)
    }

    fn eval_component_body_block(
        &mut self,
        block: &BlockStatement,
        tree: &mut MaterializedCE,
        operations: Option<&ComponentOperationIds>,
        component_spec: Option<&ComponentSpec>,
        body_mode: ComponentBodyMode,
    ) -> Result<Flow, EvalError> {
        self.scopes.push(Scope::new());
        let result = (|| {
            self.hoist(&block.statements)?;
            for statement in &block.statements {
                let flow = self.eval_component_body_statement(
                    statement,
                    tree,
                    operations,
                    component_spec,
                    body_mode,
                )?;
                if !matches!(flow, Flow::Continue) {
                    return Ok(flow);
                }
            }
            Ok(Flow::Continue)
        })();
        self.scopes.pop();
        result
    }

    fn eval_component_body_statement(
        &mut self,
        statement: &Statement,
        tree: &mut MaterializedCE,
        operations: Option<&ComponentOperationIds>,
        component_spec: Option<&ComponentSpec>,
        body_mode: ComponentBodyMode,
    ) -> Result<Flow, EvalError> {
        match statement {
            Statement::Expression(expression) => {
                if let Expression::Call(call) = expression
                    && let Expression::Identifier(method) = call.callee.as_ref()
                    && self.is_component_body_builder_call(&method.0)
                {
                    let args = call
                        .args
                        .iter()
                        .map(|arg| self.eval_expr(arg))
                        .collect::<Result<Vec<_>, _>>()?;
                    tree.initializer_calls.push(MaterializedOperation {
                        operation_id: operations.and_then(|ids| {
                            ids.builder_calls.get(&method.0.to_lowercase()).copied()
                        }),
                        name: method.0.clone(),
                        arguments: args,
                    });
                    return Ok(Flow::Continue);
                }

                let value = self.eval_expr(expression)?;
                match value {
                    Value::ComponentExpr(child) => tree.children.push(CeChild::Spawn(*child)),
                    Value::ComponentObject { id, .. } => tree.children.push(CeChild::Attach(id)),
                    Value::String(_) => tree.positionals.push(value),
                    _ => {}
                }
                Ok(Flow::Continue)
            }
            Statement::Reassign {
                target: Expression::Identifier(name),
                value,
            } if self.should_capture_component_property(
                name.0.as_str(),
                component_spec,
                body_mode,
            ) =>
            {
                tree.properties.push(MaterializedProperty {
                    operation_id: operations
                        .and_then(|ids| ids.properties.get(&name.0.to_lowercase()).copied()),
                    name: name.0.clone(),
                    value: self.eval_expr(value)?,
                });
                Ok(Flow::Continue)
            }
            Statement::Assignment(_) | Statement::Reassign { .. } | Statement::Import { .. } => {
                self.eval_statement(statement)
            }
            Statement::Return(value) => Ok(Flow::Return(match &value.value {
                Some(expression) => self.eval_expr(expression)?,
                None => Value::Null,
            })),
            Statement::Block(block) => {
                self.eval_component_body_block(block, tree, operations, component_spec, body_mode)
            }
            Statement::If(statement) => {
                if truthy(&self.eval_expr(&statement.condition)?) {
                    self.eval_component_body_block(
                        &statement.then_branch,
                        tree,
                        operations,
                        component_spec,
                        body_mode,
                    )
                } else if let Some(branch) = &statement.else_branch {
                    match branch {
                        ElseBranch::Block(block) => self.eval_component_body_block(
                            block,
                            tree,
                            operations,
                            component_spec,
                            body_mode,
                        ),
                        ElseBranch::If(nested) => self.eval_component_body_statement(
                            &Statement::If((**nested).clone()),
                            tree,
                            operations,
                            component_spec,
                            body_mode,
                        ),
                    }
                } else {
                    Ok(Flow::Continue)
                }
            }
            Statement::ForIn {
                binding,
                iterable,
                body,
            } => {
                // Iterates a copy: changes to the array during the loop
                // don't change which items it visits.
                let iterated = self.eval_expr(iterable)?;
                let values = match iterated.array_items() {
                    Some(values) => values,
                    None => {
                        let other = iterated;
                        return Err(EvalError::Runtime(format!(
                            "for/in expected array, got {other:?}"
                        )));
                    }
                };
                for value in values {
                    self.push_scope([(binding.0.clone(), value)]);
                    let flow = self.eval_component_body_block(
                        body,
                        tree,
                        operations,
                        component_spec,
                        body_mode,
                    );
                    self.scopes.pop();
                    let flow = flow?;
                    match flow {
                        Flow::Break => break,
                        Flow::LoopContinue => continue,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Continue => {}
                    }
                }
                Ok(Flow::Continue)
            }
            Statement::While { condition, body } => {
                while truthy(&self.eval_expr(condition)?) {
                    match self.eval_component_body_block(
                        body,
                        tree,
                        operations,
                        component_spec,
                        body_mode,
                    )? {
                        Flow::Break => break,
                        Flow::LoopContinue => continue,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Continue => {}
                    }
                }
                Ok(Flow::Continue)
            }
            Statement::Break => Ok(Flow::Break),
            Statement::Continue => Ok(Flow::LoopContinue),
        }
    }

    fn should_capture_component_property(
        &self,
        name: &str,
        component_spec: Option<&ComponentSpec>,
        body_mode: ComponentBodyMode,
    ) -> bool {
        if body_mode == ComponentBodyMode::PropsOnly {
            return true;
        }
        if matches!(name, "name" | "id" | "guid" | "class") {
            return true;
        }
        // A pre-existing lexical binding remains an ordinary reassignment in
        // structural bodies. Otherwise a declared field is authored component
        // data rather than a new lexical binding.
        if self.lookup(name).is_some() {
            return false;
        }
        component_spec.is_none_or(|component| component.properties.contains_key(name))
    }

    fn is_component_body_builder_call(&self, name: &str) -> bool {
        if self.lookup(name).is_some()
            || matches!(
                name,
                "print" | "assert" | "range" | "len" | "byte_len" | "query" | "query_all"
            )
        {
            return false;
        }
        !self.catalog.as_ref().is_some_and(|catalog| {
            catalog.builtins.contains(name) || catalog.apis.contains_key(&api_key(None, name))
        })
    }

    /// Every host request goes through here: values leave as plain copies
    /// ([`Value::detached`]) and arrays come back as heap arrays.
    fn dispatch(&mut self, mut request: HostRequest) -> Result<HostResponse, EvalError> {
        detach_request(&mut request);
        let response = if let Some(context) = self.context.as_deref_mut() {
            let response = self
                .host
                .dispatch_with_context(context, request)
                .map_err(EvalError::from)?;
            adopt_component_response(context, &response);
            response
        } else {
            self.host.dispatch(request)?
        };
        Ok(match response {
            HostResponse::Value(value) => HostResponse::Value(value.adopted()),
            other => other,
        })
    }

    fn emit_component(&mut self, mut tree: MaterializedCE) -> Result<HostResponse, EvalError> {
        tree.detach_values();
        if let Some(context) = self.context.as_deref_mut() {
            let response = self
                .host
                .dispatch_with_context(context, HostRequest::Emit { tree })
                .map_err(EvalError::from)?;
            adopt_component_response(context, &response);
            Ok(response)
        } else {
            self.host
                .dispatch(HostRequest::Spawn { tree })
                .map_err(Into::into)
        }
    }

    fn host_query(
        &mut self,
        selector: String,
        scope: Option<ComponentHandle>,
        multiple: bool,
    ) -> Result<Value, EvalError> {
        let response = self.dispatch(HostRequest::Query {
            selector,
            scope,
            multiple,
        })?;
        response_to_query_value(response)
    }

    fn call_api(
        &mut self,
        namespace: Option<&str>,
        name: &str,
        mut args: Vec<Value>,
    ) -> Result<Value, EvalError> {
        let key = api_key(namespace, name);
        let spec = self
            .catalog
            .as_ref()
            .and_then(|c| c.apis.get(&key))
            .cloned()
            .ok_or_else(|| EvalError::Runtime(format!("unknown host API '{key}'")))?;
        validate_args(&spec.id, &spec.signature, &mut args)?;
        let transport = args
            .into_iter()
            .map(|value| self.to_transport(value))
            .collect::<Result<Vec<_>, _>>()?;
        let request = if let Some(operation_id) = self
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.api_operation_ids.get(&key).copied())
        {
            HostRequest::CallApiById {
                operation_id,
                args: transport,
            }
        } else {
            HostRequest::CallApi {
                api_id: spec.id.clone(),
                args: transport,
            }
        };
        match self.dispatch(request)? {
            HostResponse::Transport(value) => self.from_transport(value),
            HostResponse::Value(value) => Ok(value),
            HostResponse::Unit => Ok(Value::Null),
            other => component_response(other, "API result".into()),
        }
    }

    /// Resolve a type-only expression without constructing initialized data.
    fn eval_type(&self, ty: &crate::ast::TypeExpression) -> Result<Value, EvalError> {
        use crate::ast::TypeExpression;
        match ty {
            TypeExpression::Named { name, span } => match self.lookup(&name.0) {
                Some(Value::TypeTag(tag)) => Ok(Value::TypeTag(tag)),
                _ => Err(EvalError::Runtime(format!(
                    "expected primitive type tag for '{}' at {}..{}",
                    name.0, span.start, span.end
                ))),
            },
            TypeExpression::Record { fields, .. } => {
                let mut resolved = std::collections::BTreeMap::new();
                for field in fields {
                    let Value::TypeTag(tag) = self.eval_type(&field.ty)? else {
                        return Err(EvalError::Runtime(
                            "nested record types are not supported yet".into(),
                        ));
                    };
                    resolved.insert(field.name.0.clone(), tag);
                }
                Ok(Value::RecordType(crate::RecordType(resolved)))
            }
        }
    }

    /// Host API tables become ordinary heap-backed MMS tables. Transport is a
    /// snapshot boundary, but a value re-entering this session must retain the
    /// mutation and closure-capture semantics of a table literal.
    fn from_transport(&mut self, value: TransportValue) -> Result<Value, EvalError> {
        Ok(match value {
            TransportValue::Null => Value::Null,
            TransportValue::Bool(value) => Value::Bool(value),
            TransportValue::Number(value) => Value::Number(value),
            TransportValue::TypeTag(tag) => Value::TypeTag(tag),
            TransportValue::RecordType(ty) => Value::RecordType(ty),
            TransportValue::String(value) => Value::String(value),
            TransportValue::Array(values) => Value::Object(ObjectId::array(
                values
                    .into_iter()
                    .map(|value| self.from_transport(value))
                    .collect::<Result<_, _>>()?,
            )),
            TransportValue::Table(values) => {
                let values = values
                    .into_iter()
                    .map(|(key, value)| Ok((key, self.from_transport(value)?)))
                    .collect::<Result<_, EvalError>>()?;
                Value::Object(self.heap.alloc(Object::Map(values)))
            }
            TransportValue::TypedComponent {
                handle,
                component_type,
            } => Value::ComponentObject {
                id: handle,
                component_type,
            },
            TransportValue::Component(id) => Value::ComponentObject {
                id,
                component_type: "Component".into(),
            },
            TransportValue::Callback(_) => {
                return Err(EvalError::Runtime(
                    "a host cannot return a callback handle as a script closure".into(),
                ));
            }
        })
    }

    fn to_transport(&mut self, value: Value) -> Result<TransportValue, EvalError> {
        let mut visiting = HashSet::new();
        self.to_transport_inner(value, &mut visiting)
    }

    fn to_transport_inner(
        &mut self,
        value: Value,
        visiting: &mut HashSet<ObjectId>,
    ) -> Result<TransportValue, EvalError> {
        match value {
            Value::Null => Ok(TransportValue::Null),
            Value::Bool(v) => Ok(TransportValue::Bool(v)),
            Value::Number(v) => Ok(TransportValue::Number(v)),
            Value::TypeTag(tag) => Ok(TransportValue::TypeTag(tag)),
            Value::RecordType(ty) => Ok(TransportValue::RecordType(ty)),
            Value::String(v) | Value::Identifier(v) => Ok(TransportValue::String(v)),
            Value::Array(values) => values
                .into_iter()
                .map(|v| self.to_transport_inner(v, visiting))
                .collect::<Result<_, _>>()
                .map(TransportValue::Array),
            Value::Map(map) => map
                .into_iter()
                .map(|(k, v)| Ok((k, self.to_transport_inner(v, visiting)?)))
                .collect::<Result<_, EvalError>>()
                .map(TransportValue::Table),
            Value::Object(id) => {
                if !visiting.insert(id.clone()) {
                    return Err(EvalError::Host(HostError {
                        kind: HostErrorKind::Conversion,
                        operation: "value_conversion".into(),
                        message: "cyclic table cannot cross the host boundary".into(),
                    }));
                }
                let converted = if let Some(items) = id.with_array(Clone::clone) {
                    items
                        .into_iter()
                        .map(|v| self.to_transport_inner(v, visiting))
                        .collect::<Result<_, _>>()
                        .map(TransportValue::Array)
                } else {
                    let map = id
                        .with_map(Clone::clone)
                        .ok_or_else(|| EvalError::Runtime("stale table reference".into()))?;
                    map.into_iter()
                        .map(|(k, v)| Ok((k, self.to_transport_inner(v, visiting)?)))
                        .collect::<Result<_, EvalError>>()
                        .map(TransportValue::Table)
                };
                visiting.remove(&id);
                converted
            }
            Value::ComponentObject { id, component_type } => Ok(TransportValue::TypedComponent {
                handle: id,
                component_type,
            }),
            function @ Value::Function { .. } => {
                let context = self
                    .context
                    .as_deref_mut()
                    .ok_or_else(|| EvalError::Runtime("callbacks require a session".into()))?;
                let handle = context.allocate_callback();
                self.callbacks.insert(handle, function);
                Ok(TransportValue::Callback(handle))
            }
            other => Err(EvalError::Host(HostError {
                kind: HostErrorKind::Conversion,
                operation: "value_conversion".into(),
                message: format!("value {other:?} cannot cross the host boundary"),
            })),
        }
    }

    pub(crate) fn invoke_value(
        &mut self,
        callback: Value,
        args: Vec<Value>,
    ) -> Result<Value, EvalError> {
        let Value::Function {
            params,
            body,
            captured_env,
            ..
        } = callback
        else {
            return Err(EvalError::Runtime("callback is not callable".into()));
        };
        let result =
            self.with_closure_env(&captured_env, params, &args, |this| this.eval_block(&body));
        match result? {
            Flow::Return(value) => self.register_live_component_value(value),
            _ => Ok(Value::Null),
        }
    }

    /// Invoke a keyframe callback for one pass (see `CallbackPhase`): its
    /// top-level statements are split between the audio and visual passes,
    /// so each runs exactly once across the two.
    pub(crate) fn invoke_value_in_phase(
        &mut self,
        callback: Value,
        args: Vec<Value>,
        phase: crate::CallbackPhase,
    ) -> Result<Value, EvalError> {
        let Value::Function {
            params,
            body,
            captured_env,
            ..
        } = callback
        else {
            return Err(EvalError::Runtime("callback is not callable".into()));
        };
        let result = self.with_closure_env(&captured_env, params, &args, |this| {
            // Decide every statement's pass before any of them runs, so a local
            // bound in the visual pass can't move a later statement out of both.
            let runs: Vec<bool> = body
                .statements
                .iter()
                .map(|statement| match phase {
                    crate::CallbackPhase::Audio => this.is_audio_statement(statement),
                    crate::CallbackPhase::Visual => !this.is_audio_statement(statement),
                    crate::CallbackPhase::All => true,
                })
                .collect();
            this.scopes.push(Scope::new());
            let result: Result<Flow, EvalError> = (|| {
                this.hoist(&body.statements)?;
                for (statement, runs) in body.statements.iter().zip(runs) {
                    if !runs {
                        continue;
                    }
                    let flow = this.eval_statement(statement)?;
                    if !matches!(flow, Flow::Continue) {
                        return Ok(flow);
                    }
                }
                Ok(Flow::Continue)
            })();
            this.scopes.pop();
            result
        });
        match result? {
            Flow::Return(value) => self.register_live_component_value(value),
            _ => Ok(Value::Null),
        }
    }

    /// A statement for the audio pass: statically audio (MusicNote), or a
    /// call made directly on a variable holding an audio component. Reading
    /// that variable changes nothing.
    fn is_audio_statement(&self, statement: &Statement) -> bool {
        use crate::block_effect_analyzer::{EffectKind, classify_statement};
        if classify_statement(statement) == EffectKind::Audio {
            return true;
        }
        let Statement::Expression(Expression::Call(call)) = statement else {
            return false;
        };
        let Expression::BinaryOp {
            op: BinOpKind::Dot,
            lhs,
            ..
        } = call.callee.as_ref()
        else {
            return false;
        };
        let Expression::Identifier(name) = lhs.as_ref() else {
            return false;
        };
        matches!(
            self.lookup(&name.0),
            Some(Value::ComponentObject { component_type, .. })
                if matches!(component_type.as_str(), "AudioClip" | "AudioOscillator" | "AudioGain")
        )
    }

    fn component_field(&self, id: ComponentHandle, name: &str) -> Option<Value> {
        let fields = self
            .context
            .as_deref()
            .map(|context| &context.component_fields)
            .unwrap_or(&self.local_component_fields);
        fields.get(&id).and_then(|fields| fields.get(name)).cloned()
    }

    fn validate_field_receiver(&mut self, id: ComponentHandle) -> Result<String, EvalError> {
        if self
            .context
            .as_deref()
            .is_some_and(|context| !context.owns_component(id))
        {
            return Err(HostError {
                kind: HostErrorKind::ForeignHandle,
                operation: "component_field".into(),
                message: "component belongs to another session".into(),
            }
            .into());
        }
        let response = self.dispatch(HostRequest::ValidateComponents {
            components: vec![id],
        })?;
        if let HostResponse::Components(live) = response {
            if let Some((_, ty)) = live.into_iter().find(|(handle, _)| *handle == id) {
                return Ok(ty);
            }
        } else {
            return Err(EvalError::Runtime(
                "validate_components must return live components".into(),
            ));
        }
        if let Some(context) = self.context.as_deref_mut() {
            context.component_fields.remove(&id);
        }
        self.local_component_fields.remove(&id);
        Err(HostError {
            kind: HostErrorKind::StaleHandle,
            operation: "component_field".into(),
            message: "component no longer exists".into(),
        }
        .into())
    }

    fn set_component_field(
        &mut self,
        id: ComponentHandle,
        name: String,
        value: Value,
    ) -> Result<(), EvalError> {
        let ty = self.validate_field_receiver(id)?;
        let native = matches!(name.as_str(), "query" | "query_all")
            || self
                .catalog
                .as_ref()
                .and_then(|catalog| catalog.components.get(&ty.to_lowercase()))
                .is_some_and(|spec| {
                    spec.methods
                        .keys()
                        .any(|key| key.eq_ignore_ascii_case(&name))
                        || spec
                            .properties
                            .keys()
                            .any(|key| key.eq_ignore_ascii_case(&name))
                });
        if native {
            return Err(EvalError::Runtime(format!(
                "cannot replace native component member '{name}'"
            )));
        }
        let fields = self
            .context
            .as_deref_mut()
            .map(|context| &mut context.component_fields)
            .unwrap_or(&mut self.local_component_fields);
        fields.entry(id).or_default().insert(name, value);
        Ok(())
    }
}

pub(crate) fn response_to_query_value(response: HostResponse) -> Result<Value, EvalError> {
    match response {
        HostResponse::Component {
            handle,
            component_type,
        } => Ok(Value::ComponentObject {
            id: handle,
            component_type,
        }),
        HostResponse::Components(values) => Ok(Value::Object(ObjectId::array(
            values
                .into_iter()
                .map(|(id, component_type)| Value::ComponentObject { id, component_type })
                .collect(),
        ))),
        HostResponse::Value(value) => Ok(value.adopted()),
        HostResponse::Transport(value) => transport_to_value(value),
        HostResponse::Unit => Ok(Value::Null),
        HostResponse::Source(_) => Err(EvalError::Host(HostError {
            kind: HostErrorKind::InvalidRequest,
            operation: "query".into(),
            message: "host returned source data for a query".into(),
        })),
    }
}

fn detach_request(request: &mut HostRequest) {
    match request {
        HostRequest::RegisterComponent { tree }
        | HostRequest::Emit { tree }
        | HostRequest::Spawn { tree }
        | HostRequest::Register { tree } => tree.detach_values(),
        HostRequest::InvokeComponentMethod { args, .. }
        | HostRequest::InvokeComponentMethodByName { args, .. } => {
            for arg in args {
                *arg = std::mem::replace(arg, Value::Null).detached();
            }
        }
        _ => {}
    }
}

pub(crate) fn adopt_component_response(context: &mut HostContext, response: &HostResponse) {
    match response {
        HostResponse::Component { handle, .. } => context.adopt_component(*handle),
        HostResponse::Components(values) => {
            for (handle, _) in values {
                context.adopt_component(*handle);
            }
        }
        _ => {}
    }
}

pub(crate) fn transport_to_value(value: TransportValue) -> Result<Value, EvalError> {
    Ok(match value {
        TransportValue::Null => Value::Null,
        TransportValue::Bool(v) => Value::Bool(v),
        TransportValue::Number(v) => Value::Number(v),
        TransportValue::TypeTag(tag) => Value::TypeTag(tag),
        TransportValue::RecordType(ty) => Value::RecordType(ty),
        TransportValue::String(v) => Value::String(v),
        TransportValue::Array(values) => Value::Object(ObjectId::array(
            values
                .into_iter()
                .map(transport_to_value)
                .collect::<Result<_, _>>()?,
        )),
        TransportValue::Table(values) => Value::Map(
            values
                .into_iter()
                .map(|(k, v)| Ok((k, transport_to_value(v)?)))
                .collect::<Result<_, EvalError>>()?,
        ),
        TransportValue::TypedComponent {
            handle,
            component_type,
        } => Value::ComponentObject {
            id: handle,
            component_type,
        },
        TransportValue::Component(id) => Value::ComponentObject {
            id,
            component_type: "Component".into(),
        },
        TransportValue::Callback(_) => {
            return Err(EvalError::Runtime(
                "a host cannot return a callback handle as a script closure".into(),
            ));
        }
    })
}

/// Checks `args` against `signature`. A `wu` value passed where the host
/// expects a float becomes a plain number: world units are the engine's float
/// unit, as the legacy evaluator treated them.
pub(crate) fn validate_args(
    name: &str,
    signature: &ValueSignature,
    args: &mut [Value],
) -> Result<(), EvalError> {
    for (ty, arg) in signature.arguments.iter().zip(args.iter_mut()) {
        if let Value::Dimension {
            value,
            unit: crate::token::Unit::WorldUnits,
        } = *arg
            && matches!(ty, crate::ValueType::F32 | crate::ValueType::F64 | crate::ValueType::Number)
        {
            *arg = Value::Number(value);
        }
    }
    let too_few = args.len() < signature.minimum_arguments;
    let too_many = !signature.variadic && args.len() > signature.arguments.len();
    if too_few || too_many {
        let expected = if signature.minimum_arguments == signature.arguments.len() {
            signature.arguments.len().to_string()
        } else {
            format!(
                "{}..={}",
                signature.minimum_arguments,
                signature.arguments.len()
            )
        };
        return Err(EvalError::Runtime(format!(
            "'{name}' expects {expected} argument(s), got {}",
            args.len()
        )));
    }
    for (index, ty) in signature.arguments.iter().take(args.len()).enumerate() {
        if !ty.accepts(&args[index]) {
            return Err(EvalError::Runtime(format!(
                "argument {} to '{name}' has the wrong type: expected {}, got {}",
                index + 1,
                ty.name(),
                value_kind(&args[index])
            )));
        }
    }
    Ok(())
}

pub(crate) fn unknown<'a>(kind: &str, name: &str, known: impl Iterator<Item = &'a str>) -> EvalError {
    let suggestion = known
        .min_by_key(|candidate| edit_distance(&candidate.to_lowercase(), &name.to_lowercase()));
    let suffix = suggestion.map_or(String::new(), |candidate| {
        format!("; did you mean '{candidate}'?")
    });
    EvalError::Runtime(format!("unknown {kind} '{name}'{suffix}"))
}

fn edit_distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.chars().count()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, cb) in b.chars().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (row[j + 1] + 1)
                .min(row[j] + 1)
                .min(previous + usize::from(ca != cb));
            previous = old;
        }
    }
    *row.last().unwrap()
}

fn component_response(response: HostResponse, component_type: String) -> Result<Value, EvalError> {
    match response {
        HostResponse::Component {
            handle,
            component_type,
        } => Ok(Value::ComponentObject {
            id: handle,
            component_type,
        }),
        HostResponse::Value(value) => Ok(value),
        HostResponse::Unit => Ok(Value::Null),
        HostResponse::Transport(value) => transport_to_value(value),
        HostResponse::Components(mut values) if values.len() == 1 => {
            let (id, ty) = values.remove(0);
            Ok(Value::ComponentObject {
                id,
                component_type: ty,
            })
        }
        _ => Err(EvalError::Runtime(format!(
            "host did not return a component for {component_type}"
        ))),
    }
}

pub(crate) fn range(args: &[Value]) -> Result<Value, EvalError> {
    let (start, end) = match args {
        [Value::Number(end)] => (0, *end as i64),
        [Value::Number(start), Value::Number(end)] => (*start as i64, *end as i64),
        _ => {
            return Err(EvalError::Runtime(
                "range expects one or two numbers".into(),
            ));
        }
    };
    Ok(Value::Object(ObjectId::array(
        (start..end).map(|n| Value::Number(n as f64)).collect(),
    )))
}

pub(crate) fn math(method: &str, args: &[Value]) -> Result<Value, EvalError> {
    let number = |index: usize| match args.get(index) {
        Some(Value::Number(value)) => Ok(*value),
        _ => Err(EvalError::Runtime(format!(
            "Math.{method}(): argument {index} must be a number"
        ))),
    };
    let require_len = |expected: usize| {
        if args.len() == expected {
            Ok(())
        } else {
            Err(EvalError::Runtime(format!(
                "Math.{method}(): expected {expected} arguments, got {}",
                args.len()
            )))
        }
    };

    match method {
        "sin" | "cos" | "tan" | "sqrt" | "abs" | "floor" | "ceil" | "round" | "atan" => {
            require_len(1)?;
            let value = number(0)?;
            Ok(Value::Number(match method {
                "sin" => value.sin(),
                "cos" => value.cos(),
                "tan" => value.tan(),
                "sqrt" => value.sqrt(),
                "abs" => value.abs(),
                "floor" => value.floor(),
                "ceil" => value.ceil(),
                "round" => value.round(),
                "atan" => value.atan(),
                _ => unreachable!(),
            }))
        }
        "atan2" => {
            require_len(2)?;
            Ok(Value::Number(number(0)?.atan2(number(1)?)))
        }
        "perlin" if matches!(args.len(), 2 | 3) => Ok(Value::Number(crate::math::perlin(
            number(0)?,
            number(1)?,
            if args.len() == 3 {
                Some(number(2)?)
            } else {
                None
            },
        ))),
        "perlin" => Err(EvalError::Runtime(
            "Math.perlin(): expected 2 or 3 numeric arguments".into(),
        )),
        "min" | "max" if args.len() >= 2 => {
            let mut result = number(0)?;
            for index in 1..args.len() {
                let value = number(index)?;
                result = if method == "min" { result.min(value) } else { result.max(value) };
            }
            Ok(Value::Number(result))
        }
        "min" | "max" => Err(EvalError::Runtime(format!(
            "Math.{method}(): expected at least 2 arguments, got {}",
            args.len()
        ))),
        "clamp" => {
            require_len(3)?;
            Ok(Value::Number(number(0)?.clamp(number(1)?, number(2)?)))
        }
        "smoothstep" => {
            require_len(3)?;
            let value = number(0)?;
            let edge0 = number(1)?;
            let edge1 = number(2)?;
            if (edge1 - edge0).abs() <= f64::EPSILON {
                return Err(EvalError::Runtime(
                    "Math.smoothstep(): edge0 and edge1 must be distinct".into(),
                ));
            }
            let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
            Ok(Value::Number(t * t * (3.0 - 2.0 * t)))
        }
        "dot" => {
            require_len(2)?;
            let lhs = number_array(&args[0], "Math.dot(): argument 0")?;
            let rhs = number_array(&args[1], "Math.dot(): argument 1")?;
            if lhs.len() != rhs.len() {
                return Err(EvalError::Runtime(format!(
                    "Math.dot(): arrays must have equal length, got {} and {}",
                    lhs.len(),
                    rhs.len()
                )));
            }
            Ok(Value::Number(
                lhs.iter().zip(rhs).map(|(lhs, rhs)| lhs * rhs).sum(),
            ))
        }
        "cross" => {
            require_len(2)?;
            let lhs = number_array(&args[0], "Math.cross(): argument 0")?;
            let rhs = number_array(&args[1], "Math.cross(): argument 1")?;
            if lhs.len() != 3 || rhs.len() != 3 {
                return Err(EvalError::Runtime(
                    "Math.cross(): both arguments must be three-element arrays".into(),
                ));
            }
            Ok(Value::Object(ObjectId::array(vec![
                Value::Number(lhs[1] * rhs[2] - lhs[2] * rhs[1]),
                Value::Number(lhs[2] * rhs[0] - lhs[0] * rhs[2]),
                Value::Number(lhs[0] * rhs[1] - lhs[1] * rhs[0]),
            ])))
        }
        _ => Err(EvalError::Runtime(format!(
            "unknown or invalid Math.{method}"
        ))),
    }
}

fn number_array(value: &Value, context: &str) -> Result<Vec<f64>, EvalError> {
    let Some(values) = value.array_items() else {
        return Err(EvalError::Runtime(format!("{context} must be an array")));
    };
    values
        .iter()
        .map(|value| match value {
            Value::Number(value) => Ok(*value),
            _ => Err(EvalError::Runtime(format!(
                "{context} contains a non-number"
            ))),
        })
        .collect()
}

/// `base[index]` for already evaluated values.
fn index_value(base: Value, index: Value) -> Result<Value, EvalError> {
    match (base, index) {
        (Value::Array(values), Value::Number(index)) => {
            Ok(values.get(index as usize).cloned().unwrap_or(Value::Null))
        }
        (Value::Map(values), Value::String(key))
        | (Value::Map(values), Value::Identifier(key)) => {
            Ok(values.get(&key).cloned().unwrap_or(Value::Null))
        }
        (Value::RecordType(ty), Value::String(key))
        | (Value::RecordType(ty), Value::Identifier(key)) => Ok(ty
            .0
            .get(&key)
            .copied()
            .map(Value::TypeTag)
            .unwrap_or(Value::Null)),
        (Value::Object(id), Value::Number(index)) if id.is_array() => Ok(id
            .with_array(|values| values.get(index as usize).cloned().unwrap_or(Value::Null))
            .unwrap_or(Value::Null)),
        (Value::Object(id), Value::String(key))
        | (Value::Object(id), Value::Identifier(key)) => id
            .with_map(|values| values.get(&key).cloned().unwrap_or(Value::Null))
            .ok_or_else(|| EvalError::Runtime("indexing an array needs a number".into())),
        (base, index) => Err(EvalError::Runtime(format!(
            "invalid index operation: can't index {} with {}",
            value_kind(&base),
            value_kind(&index)
        ))),
    }
}

/// The result of `push_to_array`.
enum Pushed {
    /// The new length after an array push.
    Length(Value),
    /// A receiver that isn't an array, for ordinary method dispatch.
    Receiver(Value),
}

fn push_value(items: &mut Vec<Value>, args: &[Value]) -> Result<Value, EvalError> {
    let [value] = args else {
        return Err(EvalError::Runtime("push expects exactly one value".into()));
    };
    items.push(value.clone());
    Ok(Value::Number(items.len() as f64))
}

/// Pushes onto `base[key]` in place when `base` is a table whose entry is an
/// array. `None` means there was no array there.
fn push_to_entry(base: &Value, key: &str, args: &[Value]) -> Result<Option<Value>, EvalError> {
    let Value::Object(id) = base else {
        return Ok(None);
    };
    id.with_map_mut(|map| match map.get_mut(key) {
        Some(Value::Array(items)) => Some(push_value(items, args)),
        _ => None,
    })
    .ok_or_else(|| EvalError::Runtime("stale table reference".into()))?
    .transpose()
}

pub(crate) fn binary_values(op: &BinOpKind, lhs: Value, rhs: Value) -> Result<Value, EvalError> {
    if matches!(op, BinOpKind::Eq | BinOpKind::NotEq) {
        for (value, other) in [(&lhs, &rhs), (&rhs, &lhs)] {
            if let Value::Identifier(name) = value
                && (matches!(other, Value::TypeTag(_)) || TypeTag::from_name(name).is_some())
            {
                return Err(EvalError::Runtime(format!(
                    "unbound type tag '{name}'; import the type from \"types\" before comparing it"
                )));
            }
        }
    } else if matches!(&lhs, Value::TypeTag(_) | Value::RecordType(_))
        || matches!(&rhs, Value::TypeTag(_) | Value::RecordType(_))
    {
        return Err(EvalError::Runtime(
            "type tags support identity equality, not arithmetic or ordering".into(),
        ));
    }
    match (op, lhs, rhs) {
        (BinOpKind::Add, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a + b)),
        (BinOpKind::Add, Value::String(a), b) => Ok(Value::String(a + &value_text(&b))),
        (BinOpKind::Add, a, Value::String(b)) => Ok(Value::String(value_text(&a) + &b)),
        (BinOpKind::Sub, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a - b)),
        (BinOpKind::Mul, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a * b)),
        (BinOpKind::Div, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a / b)),
        (BinOpKind::Rem, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a % b)),
        // Unit values scale by plain numbers and add to the same unit.
        (BinOpKind::Mul, Value::Dimension { value, unit }, Value::Number(n))
        | (BinOpKind::Mul, Value::Number(n), Value::Dimension { value, unit }) => {
            Ok(Value::Dimension { value: value * n, unit })
        }
        (BinOpKind::Div, Value::Dimension { value, unit }, Value::Number(n)) => {
            Ok(Value::Dimension { value: value / n, unit })
        }
        (
            op @ (BinOpKind::Add | BinOpKind::Sub),
            Value::Dimension { value: a, unit },
            Value::Dimension { value: b, unit: other },
        ) if unit == other => Ok(Value::Dimension {
            value: if matches!(op, BinOpKind::Add) { a + b } else { a - b },
            unit,
        }),
        // Query and event adapters can use different dispatch type names for
        // the same live component. Identity belongs to its opaque handle.
        (
            BinOpKind::Eq,
            Value::ComponentObject { id: a, .. },
            Value::ComponentObject { id: b, .. },
        ) => Ok(Value::Bool(a == b)),
        (
            BinOpKind::NotEq,
            Value::ComponentObject { id: a, .. },
            Value::ComponentObject { id: b, .. },
        ) => Ok(Value::Bool(a != b)),
        (BinOpKind::Eq, a, b) => Ok(Value::Bool(values_equal(&a, &b))),
        (BinOpKind::NotEq, a, b) => Ok(Value::Bool(!values_equal(&a, &b))),
        (BinOpKind::Lt, Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a < b)),
        (BinOpKind::Gt, Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a > b)),
        (BinOpKind::LtEq, Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a <= b)),
        (BinOpKind::GtEq, Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a >= b)),
        (_, a, b) => Err(EvalError::Runtime(format!(
            "invalid binary operands {a:?} and {b:?}"
        ))),
    }
}

/// `==`: arrays compare by contents (so `[1, 2] == [1, 2]`); tables, like
/// everything else, compare as values, which for a heap table is identity.
fn values_equal(a: &Value, b: &Value) -> bool {
    match (a.array_items(), b.array_items()) {
        (Some(a), Some(b)) => {
            a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| values_equal(a, b))
        }
        _ => a == b,
    }
}

fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
}

/// Like the load-time `print`, arrays and tables are shown element by element
/// rather than as debug output, here with sorted keys. Heap tables are copied
/// out before formatting so nested tables never take the heap lock twice, and
/// nesting past a few levels (or a table that contains itself) is cut short.
pub(crate) fn print_text(value: &Value) -> String {
    print_text_at(value, 0)
}

fn print_text_at(value: &Value, depth: usize) -> String {
    const MAX_DEPTH: usize = 6;
    let entries = |map: &HashMap<String, Value>| {
        let mut keys: Vec<_> = map.keys().collect();
        keys.sort();
        keys.into_iter()
            .map(|key| format!("{key}: {}", print_text_at(&map[key], depth + 1)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    match value {
        Value::Array(_) | Value::Map(_) | Value::Object(_) if depth >= MAX_DEPTH => "...".into(),
        Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(|item| print_text_at(item, depth + 1))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Map(map) => format!("{{{}}}", entries(map)),
        Value::Object(id) if id.is_array() => {
            print_text_at(&id.with_array(|items| Value::Array(items.clone())).unwrap(), depth)
        }
        Value::Object(id) => match id.with_map(|map| map.clone()) {
            Some(map) => format!("{{{}}}", entries(&map)),
            None => "{}".into(),
        },
        other => value_text(other),
    }
}

pub(crate) fn value_text(value: &Value) -> String {
    match value {
        Value::String(s) | Value::Identifier(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::TypeTag(tag) => format!("<type {tag}>"),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        other => format!("{:?}", other.clone().detached()),
    }
}

#[cfg(test)]
mod component_identity_tests {
    use super::*;

    #[test]
    fn equality_uses_component_handles_independent_of_dispatch_labels() {
        let component = |raw, label: &str| Value::ComponentObject {
            id: crate::host::ComponentHandle::from_raw(raw),
            component_type: label.into(),
        };
        for (other, equal) in [
            (component(7, "renderable"), true),
            (component(8, "Renderable"), false),
        ] {
            let authored = component(7, "Renderable");
            assert_eq!(
                binary_values(&BinOpKind::Eq, authored.clone(), other.clone()).unwrap(),
                Value::Bool(equal)
            );
            assert_eq!(
                binary_values(&BinOpKind::NotEq, authored, other).unwrap(),
                Value::Bool(!equal)
            );
        }
    }
}

/// A short name for what `value` is, for type errors.
fn value_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a bool",
        Value::Number(_) => "a number",
        Value::String(_) | Value::Identifier(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(id) if id.is_array() => "an array",
        Value::Map(_) | Value::Object(_) => "a table",
        Value::ComponentObject { .. } => "a component",
        Value::Function { .. } => "a function",
        _ => "another kind of value",
    }
}

/// `message` with the line and column of byte `offset` in `source`, and that
/// line with a caret under the column.
pub(crate) fn located(source: &str, offset: usize, message: &str) -> String {
    let offset = offset.min(source.len());
    let before = &source[..offset];
    let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
    let column = before.rfind('\n').map_or(offset + 1, |newline| offset - newline);
    let text = source.lines().nth(line - 1).unwrap_or("");
    let caret = " ".repeat(column.saturating_sub(1));
    format!("line {line}, column {column}: {message}\n  {text}\n  {caret}^")
}

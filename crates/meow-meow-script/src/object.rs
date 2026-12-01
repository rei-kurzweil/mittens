use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use crate::ComponentHandle;
use crate::ast::BlockStatement;
use crate::block_effect_analyzer::BlockEffectAnalysis;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinTableKind {
    Math,
    MusicNote,
}

// ---------------------------------------------------------------------------
// Materialized component expression
// ---------------------------------------------------------------------------

/// A fully-evaluated component expression: all values are concrete `Value`s,
/// all control flow has been expanded, all constructor args evaluated.
///
/// Produced by the evaluator when a `ComponentExpression` AST node is
/// evaluated. Passed to `spawn_tree` in the registry — no MMS expression
/// evaluation needed on the main thread.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeClosure {
    pub body: BlockStatement,
    pub captured_env: CapturedEnv,
    pub heap: HeapHandle,
    pub analysis: Option<BlockEffectAnalysis>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterializedOperation {
    /// Source-visible operation name retained for diagnostics and legacy
    /// compatibility. Configured hosts dispatch with `operation_id`.
    pub name: String,
    /// Opaque identity resolved from the configured RuntimeSpec.
    /// Open and legacy runtimes leave this unset.
    pub operation_id: Option<crate::OperationId>,
    pub arguments: Vec<Value>,
}

/// The single constructor selected by a component expression.
///
/// Bare syntax selects the component declaration's default constructor and
/// therefore has no source-visible name. A leading named call selects an
/// alternate constructor. In either case there is exactly one constructor;
/// configured runtimes attach its opaque host operation identity here.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterializedConstructor {
    pub name: Option<String>,
    pub operation_id: Option<crate::OperationId>,
    pub arguments: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterializedProperty {
    /// Source-visible property name retained for diagnostics and legacy
    /// compatibility. Configured hosts dispatch with `operation_id`.
    pub name: String,
    /// Opaque identity resolved from the configured RuntimeSpec.
    /// Open and legacy runtimes leave this unset.
    pub operation_id: Option<crate::OperationId>,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterializedCE {
    /// Component type name (short or full, e.g. `"T"` / `"Transform"`).
    pub component_type: String,
    /// When true, `name = expr` inside the CE body is captured as a named
    /// component property instead of a lexical reassignment.
    pub component_property_assignment_only: bool,
    /// The one constructor selected by this expression. Bare `T {}` syntax
    /// selects the default constructor; `T.position(...) {}` selects a named
    /// constructor. Open and legacy runtimes leave its operation ID unset.
    pub constructor: MaterializedConstructor,
    /// Remaining chained constructor calls + body initializer calls, in source order.
    /// e.g. `.scale(...)` after `.position(...)`, plus `fps_rotation()` in the body.
    pub initializer_calls: Vec<MaterializedOperation>,
    /// Named property assignments from the body, e.g. `intensity = 0.9`.
    pub properties: Vec<MaterializedProperty>,
    /// String-type positional content (e.g. `Text { "hello " + name }`).
    pub positionals: Vec<Value>,
    /// Deferred executable block payload for components that own imperative
    /// runtime bodies, such as `Keyframe.at(...) { ... }`.
    pub deferred_block: Option<RuntimeClosure>,
    /// Session-owned deferred body. Configured retained sessions use this
    /// transport-safe reference instead of copying `deferred_block` to a host.
    pub deferred_callback: Option<crate::SessionCallbackRef>,
    /// Immutable phase classification retained alongside `deferred_callback`.
    /// It is absent for callback-free component trees.
    pub deferred_callback_effect_profile: Option<crate::KeyframeEffectProfile>,
    /// Child component trees, in source order. Each entry is either a CE to
    /// spawn fresh, or a pre-Registered `ComponentHandle` to splice in.
    pub children: Vec<CeChild>,
}

/// A child slot inside a `MaterializedCE`.
///
/// `Spawn` is the normal case (the body produced a fresh CE). `Attach` is used
/// when the body referenced a `Value::ComponentObject` — a previously
/// `Register`ed component — that should be attached as a child rather than
/// re-created.
#[derive(Debug, Clone, PartialEq)]
pub enum CeChild {
    Spawn(MaterializedCE),
    Attach(ComponentHandle),
}

// ---------------------------------------------------------------------------
// Runtime values
// ---------------------------------------------------------------------------

/// Runtime value representation for Meow Meow evaluation.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    /// A type identity, never an ordinary number or type-name string.
    TypeTag(crate::TypeTag),
    RecordType(crate::RecordType),
    /// Opaque session-owned event connection returned by `on`.
    EventBinding(crate::CallbackHandle),
    /// Numeric value tagged with a source-level unit suffix (e.g. `50%`,
    /// `20gu`, `30deg`). Produced by `Expression::Dimension`. Consumers
    /// such as the Style setters use this to disambiguate `Percent` vs
    /// `GlyphUnits` at the boundary between MMS values and engine types.
    Dimension {
        value: f64,
        unit: crate::token::Unit,
    },
    String(String),
    Array(Vec<Value>),
    Map(HashMap<String, Value>),

    /// A live engine component (already spawned). Holds the engine-side
    /// `ComponentHandle` and the MMS component type name (e.g. `"Anim"`, `"T"`).
    /// Produced when `let x = CE` is evaluated with a live reply channel
    /// (`eval_with_world`). The `component_type` drives method dispatch.
    ComponentObject {
        id: ComponentHandle,
        component_type: String,
    },

    /// Heap-allocated MMS object (map / record / instance).
    Object(ObjectId),

    /// Symbolic identifier value (e.g. enum-like flags passed to constructors).
    Identifier(String),

    /// Host-provided built-in namespace/table.
    BuiltinTable(BuiltinTableKind),

    /// A fully-evaluated component expression ready to spawn.
    /// Produced whenever a `ComponentExpression` AST node is evaluated.
    ComponentExpr(Box<MaterializedCE>),

    /// A closure: params, body AST, and the variables it captured by
    /// reference (see [`Binding`]).
    Function {
        params: Vec<String>,
        // Code is immutable after materialization. Captured scopes and callback
        // lookups clone function values frequently; never deep-copy their ASTs.
        body: Arc<crate::ast::BlockStatement>,
        captured_env: CapturedEnv,
        heap: HeapHandle,
    },

    /// A loaded module: named exports + ordered sequence of root CE emits.
    Module {
        /// Ordinary exports. Component exports in a live session are registered
        /// once here so repeated ordinary imports retain their identity.
        named: HashMap<String, Value>,
        /// Deferred component templates explicitly exported for `import ast`.
        /// This is deliberately separate from `named`: an ordinary import must
        /// never consume or overwrite the template view.
        ast_named: HashMap<String, MaterializedCE>,
        sequence: Vec<MaterializedCE>,
        /// Live ordinary-import instances for positional component exports.
        /// Templates stay in `sequence`; this map preserves live identity.
        live_sequence: HashMap<usize, Value>,
        heap: HeapHandle,
    },
}

// ---------------------------------------------------------------------------
// MMS heap objects
// ---------------------------------------------------------------------------

/// A table or array on the MMS heap. Copying the handle shares the object
/// (`let b = a` aliases), and the object is freed when its last handle goes.
/// An object that contains itself, directly or through others, is a cycle
/// and is not freed (the VM heap's collector covers that; meowbyte step 4).
#[derive(Clone)]
pub struct ObjectId(Arc<Mutex<Object>>);

impl ObjectId {
    pub fn new(object: Object) -> Self {
        Self(Arc::new(Mutex::new(object)))
    }

    pub fn array(items: Vec<Value>) -> Self {
        Self::new(Object::Array(items))
    }

    /// A copy of the object's current contents.
    pub fn get(&self) -> Option<Object> {
        Some(self.0.lock().ok()?.clone())
    }

    pub fn is_array(&self) -> bool {
        self.0.lock().is_ok_and(|object| matches!(*object, Object::Array(_)))
    }

    /// `f` on the table's fields; `None` if this is not a table.
    pub fn with_map<R>(&self, f: impl FnOnce(&HashMap<String, Value>) -> R) -> Option<R> {
        match &*self.0.lock().ok()? {
            Object::Map(map) => Some(f(map)),
            Object::Array(_) => None,
        }
    }

    pub fn with_map_mut<R>(&self, f: impl FnOnce(&mut HashMap<String, Value>) -> R) -> Option<R> {
        match &mut *self.0.lock().ok()? {
            Object::Map(map) => Some(f(map)),
            Object::Array(_) => None,
        }
    }

    /// `f` on the array's items; `None` if this is not an array.
    pub fn with_array<R>(&self, f: impl FnOnce(&Vec<Value>) -> R) -> Option<R> {
        match &*self.0.lock().ok()? {
            Object::Array(items) => Some(f(items)),
            Object::Map(_) => None,
        }
    }

    pub fn with_array_mut<R>(&self, f: impl FnOnce(&mut Vec<Value>) -> R) -> Option<R> {
        match &mut *self.0.lock().ok()? {
            Object::Array(items) => Some(f(items)),
            Object::Map(_) => None,
        }
    }
}

/// Handles are equal when they share one object (identity).
impl PartialEq for ObjectId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for ObjectId {}

impl Hash for ObjectId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}

/// Never prints the contents: an object can contain itself.
impl std::fmt::Debug for ObjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = if self.is_array() { "array" } else { "table" };
        write!(f, "ObjectId({kind} {:p})", Arc::as_ptr(&self.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    /// Simple string-keyed map.
    Map(HashMap<String, Value>),
    /// An array: `[...]` literals and arrays from the host.
    Array(Vec<Value>),
}

/// Allocates heap objects. Objects own themselves (reference counted), so the
/// handle holds no storage; it is kept as the allocation entry point.
#[derive(Debug, Clone, Default)]
pub struct HeapHandle(Arc<()>);

impl HeapHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc(&self, object: Object) -> ObjectId {
        ObjectId::new(object)
    }
}

impl PartialEq for HeapHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// One variable's storage. Closures capture variables by reference: a
/// closure holds the `Binding`s of the outer variables its body names, so it
/// reads their current values and its writes persist. `None` is a declared
/// (hoisted) variable whose `let` hasn't run yet.
///
/// A closure stored in a variable it captures (a recursive local `fn`) keeps
/// that variable alive: a reference cycle until the VM heap's collector
/// (meowbyte step 4).
#[derive(Clone, Default)]
pub struct Binding(Arc<Mutex<Option<Value>>>);

impl Binding {
    pub fn new(value: Value) -> Self {
        Self(Arc::new(Mutex::new(Some(value))))
    }

    /// A hoisted variable, not yet initialized.
    pub fn declared() -> Self {
        Self::default()
    }

    /// The current value; `None` before the variable's `let` runs.
    pub fn get(&self) -> Option<Value> {
        self.0.lock().expect("binding lock poisoned").clone()
    }

    pub fn is_initialized(&self) -> bool {
        self.0.lock().expect("binding lock poisoned").is_some()
    }

    pub fn set(&self, value: Value) {
        *self.0.lock().expect("binding lock poisoned") = Some(value);
    }

    /// Mutate the value in place (e.g. `items.push(x)` without copying).
    pub fn with_value_mut<R>(&self, f: impl FnOnce(&mut Value) -> R) -> Option<R> {
        self.0.lock().expect("binding lock poisoned").as_mut().map(f)
    }
}

/// Bindings are the same variable only if they share storage.
impl PartialEq for Binding {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Never prints the value: a closure's environment can contain the closure.
impl std::fmt::Debug for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.is_initialized() { "Binding(..)" } else { "Binding(declared)" })
    }
}

impl Value {
    /// A plain copy for the host: heap arrays become `Value::Array` and heap
    /// tables `Value::Map`, all the way down, so host code sees data, never
    /// handles into the session. A table or array that contains itself is
    /// cut with `null` where it repeats.
    pub fn detached(self) -> Value {
        detach(self, &mut Vec::new())
    }

    /// Arrays from the host become heap arrays, so a script aliases them like
    /// `[...]` literals.
    pub fn adopted(self) -> Value {
        match self {
            Value::Array(items) => {
                Value::Object(ObjectId::array(items.into_iter().map(Value::adopted).collect()))
            }
            Value::Map(fields) => Value::Map(
                fields
                    .into_iter()
                    .map(|(key, value)| (key, value.adopted()))
                    .collect(),
            ),
            other => other,
        }
    }

    /// The items of an array (heap or plain), copied.
    pub fn array_items(&self) -> Option<Vec<Value>> {
        match self {
            Value::Array(items) => Some(items.clone()),
            Value::Object(id) => id.with_array(Clone::clone),
            _ => None,
        }
    }

    pub fn is_array(&self) -> bool {
        match self {
            Value::Array(_) => true,
            Value::Object(id) => id.is_array(),
            _ => false,
        }
    }
}

fn detach(value: Value, stack: &mut Vec<ObjectId>) -> Value {
    match value {
        Value::Object(id) => {
            if stack.contains(&id) {
                return Value::Null;
            }
            stack.push(id.clone());
            let plain = match id.get() {
                Some(Object::Array(items)) => {
                    Value::Array(items.into_iter().map(|item| detach(item, stack)).collect())
                }
                Some(Object::Map(fields)) => Value::Map(
                    fields
                        .into_iter()
                        .map(|(key, value)| (key, detach(value, stack)))
                        .collect(),
                ),
                None => Value::Null,
            };
            stack.pop();
            plain
        }
        Value::Array(items) => {
            Value::Array(items.into_iter().map(|item| detach(item, stack)).collect())
        }
        Value::Map(fields) => Value::Map(
            fields
                .into_iter()
                .map(|(key, value)| (key, detach(value, stack)))
                .collect(),
        ),
        other => other,
    }
}

impl MaterializedCE {
    /// Detach every value in the tree for the host (see [`Value::detached`]).
    pub fn detach_values(&mut self) {
        let detach = |value: &mut Value| {
            *value = std::mem::replace(value, Value::Null).detached();
        };
        self.constructor.arguments.iter_mut().for_each(detach);
        for call in &mut self.initializer_calls {
            call.arguments.iter_mut().for_each(detach);
        }
        for property in &mut self.properties {
            detach(&mut property.value);
        }
        self.positionals.iter_mut().for_each(detach);
        for child in &mut self.children {
            if let CeChild::Spawn(child) = child {
                child.detach_values();
            }
        }
    }
}

/// One lexical scope: each name declared in it and its storage.
pub type Scope = HashMap<String, Binding>;

/// The outer variables a closure captured, by name.
pub type CapturedEnv = Arc<Scope>;

// ---------------------------------------------------------------------------
// ObjectWorld — the MMS worker thread's evaluated object layer
// ---------------------------------------------------------------------------

/// What a scope frame can do at its boundary.
///
/// - `Block` — fully transparent: read & reassign walk past it. Used for plain
///   blocks, loops, if-bodies, and CE bodies (CE bodies are not write-barriered;
///   children can mutate parent CE locals if they choose to).
/// - `Function` — hard barrier: read & reassign both stop. Seeded with a closure's
///   `captured_env`; the function body cannot see the caller's locals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    Block,
    Function,
}

#[derive(Debug, Default)]
struct Frame {
    kind_or_root: Option<FrameKind>,
    bindings: HashMap<String, Value>,
    captured_bindings: Option<Arc<HashMap<String, Value>>>,
}

impl Frame {
    fn new(kind: FrameKind) -> Self {
        Self {
            kind_or_root: Some(kind),
            bindings: HashMap::new(),
            captured_bindings: None,
        }
    }
    fn root() -> Self {
        Self {
            kind_or_root: None,
            bindings: HashMap::new(),
            captured_bindings: None,
        }
    }
    fn is_function_barrier(&self) -> bool {
        matches!(self.kind_or_root, Some(FrameKind::Function))
    }
}

/// The scripting-side runtime container. Lives on the MMS worker thread.
///
/// Holds the lexical scope chain (a stack of frames) and the MMS-side heap.
/// Communication with the engine goes through intent channels owned by the
/// evaluator — `ObjectWorld` itself never sends intents directly.
///
/// See `docs/meow_meow/spec/env-heap-object-world.md` for the full design and
/// `docs/meow_meow/task/frame-stack-object-world.md` for the migration plan.
#[derive(Debug)]
pub struct ObjectWorld {
    frames: Vec<Frame>,
    heap: HeapHandle,
    reset_requested: bool,
}

impl Default for ObjectWorld {
    fn default() -> Self {
        Self {
            frames: vec![Frame::root()],
            heap: HeapHandle::new(),
            reset_requested: false,
        }
    }
}

impl ObjectWorld {
    /// New `ObjectWorld` with one root frame already pushed.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_heap(heap: HeapHandle) -> Self {
        Self {
            frames: vec![Frame::root()],
            heap,
            reset_requested: false,
        }
    }

    // --- Frame management ---

    pub fn push_frame(&mut self, kind: FrameKind) {
        self.frames.push(Frame::new(kind));
    }

    /// Push a function frame seeded with the closure's captured environment.
    /// This is a hard barrier: lookups inside the function will not see past it.
    pub fn push_function_frame(&mut self, captured: Arc<HashMap<String, Value>>) {
        self.frames.push(Frame {
            kind_or_root: Some(FrameKind::Function),
            bindings: HashMap::new(),
            captured_bindings: Some(captured),
        });
    }

    pub fn pop_frame(&mut self) {
        // Never pop the root frame.
        if self.frames.len() > 1 {
            self.frames.pop();
        }
    }

    pub fn frame_depth(&self) -> usize {
        self.frames.len()
    }

    pub fn request_reset(&mut self) {
        self.reset_requested = true;
    }

    pub fn take_reset_requested(&mut self) -> bool {
        std::mem::take(&mut self.reset_requested)
    }

    // --- Variable environment ---

    /// Bind a name in the top (innermost) frame. Shadows outer bindings.
    pub fn bind(&mut self, name: impl Into<String>, value: Value) {
        let top = self.frames.last_mut().expect("ObjectWorld: no frames");
        top.bindings.insert(name.into(), value);
    }

    /// Look up a name. Walks frames from innermost outward; stops at a
    /// `Function` barrier (function bodies cannot see the caller's locals).
    pub fn lookup(&self, name: &str) -> Option<&Value> {
        for frame in self.frames.iter().rev() {
            if let Some(v) = frame.bindings.get(name) {
                return Some(v);
            }
            if let Some(v) = frame
                .captured_bindings
                .as_ref()
                .and_then(|captured| captured.get(name))
            {
                return Some(v);
            }
            if frame.is_function_barrier() {
                return None;
            }
        }
        None
    }

    /// Whether `name` is reachable from the current scope (same walk as `lookup`).
    pub fn has(&self, name: &str) -> bool {
        self.lookup(name).is_some()
    }

    /// Reassign an existing binding. Walks frames inward-to-outward looking for
    /// the declaring frame; stops at a `Function` barrier.
    ///
    /// Errors:
    /// - name not declared anywhere reachable
    /// - name declared only beyond the function barrier (caller's locals)
    pub fn reassign(&mut self, name: &str, value: Value) -> Result<(), String> {
        for frame in self.frames.iter_mut().rev() {
            if frame.bindings.contains_key(name) {
                frame.bindings.insert(name.to_string(), value);
                return Ok(());
            }
            if frame
                .captured_bindings
                .as_ref()
                .is_some_and(|captured| captured.contains_key(name))
            {
                frame.bindings.insert(name.to_string(), value);
                return Ok(());
            }
            if matches!(frame.kind_or_root, Some(FrameKind::Function)) {
                return Err(format!(
                    "cannot reassign '{}' from inside function (only its captured snapshot is visible)",
                    name
                ));
            }
        }
        Err(format!("reassignment: '{}' is not defined", name))
    }

    /// Flatten all frames visible from the current point into a single map for
    /// closure capture. Walks innermost outward, **including** the first
    /// `Function` barrier's frame (so a closure created inside a function sees
    /// that function's captured snapshot), then stops. Inner names shadow outer.
    pub fn snapshot_visible(&self) -> HashMap<String, Value> {
        let mut out: HashMap<String, Value> = HashMap::new();
        for frame in self.frames.iter().rev() {
            for (k, v) in &frame.bindings {
                out.entry(k.clone()).or_insert_with(|| v.clone());
            }
            if let Some(captured) = &frame.captured_bindings {
                for (k, v) in captured.iter() {
                    out.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            if frame.is_function_barrier() {
                break;
            }
        }
        out
    }

    // --- Heap access ---

    pub fn heap(&self) -> &HeapHandle {
        &self.heap
    }

    pub fn alloc_object(&self, object: Object) -> ObjectId {
        self.heap.alloc(object)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    #[test]
    fn heap_objects_are_freed_with_their_last_handle() {
        let table = ObjectId::new(Object::Map(HashMap::new()));
        let array = ObjectId::array(vec![Value::Object(table.clone())]);
        let table_weak = Arc::downgrade(&table.0);
        let array_weak = Arc::downgrade(&array.0);
        drop(table);
        assert!(table_weak.upgrade().is_some(), "the array still holds the table");
        drop(array);
        assert!(array_weak.upgrade().is_none(), "array freed");
        assert!(table_weak.upgrade().is_none(), "table freed with it");
    }

    use super::*;
    use std::sync::Arc;

    fn n(x: f64) -> Value {
        Value::Number(x)
    }

    #[test]
    fn root_frame_bind_and_lookup() {
        let mut ow = ObjectWorld::new();
        ow.bind("x", n(1.0));
        assert_eq!(ow.lookup("x"), Some(&n(1.0)));
        assert!(ow.has("x"));
        assert!(!ow.has("y"));
    }

    #[test]
    fn block_frame_is_transparent_for_read_and_write() {
        let mut ow = ObjectWorld::new();
        ow.bind("x", n(1.0));
        ow.push_frame(FrameKind::Block);
        // Read sees outer
        assert_eq!(ow.lookup("x"), Some(&n(1.0)));
        // Reassign writes through to outer
        ow.reassign("x", n(2.0)).unwrap();
        ow.pop_frame();
        assert_eq!(ow.lookup("x"), Some(&n(2.0)));
    }

    #[test]
    fn block_frame_local_let_does_not_leak() {
        let mut ow = ObjectWorld::new();
        ow.push_frame(FrameKind::Block);
        ow.bind("local", n(42.0));
        assert_eq!(ow.lookup("local"), Some(&n(42.0)));
        ow.pop_frame();
        assert_eq!(ow.lookup("local"), None);
    }

    #[test]
    fn function_frame_blocks_read_of_caller_locals() {
        let mut ow = ObjectWorld::new();
        ow.bind("caller_var", n(1.0));
        let mut captured = HashMap::new();
        captured.insert("captured_var".to_string(), n(99.0));
        ow.push_function_frame(Arc::new(captured));
        assert_eq!(ow.lookup("captured_var"), Some(&n(99.0)));
        assert_eq!(ow.lookup("caller_var"), None);
    }

    #[test]
    fn function_frame_blocks_reassign_of_caller_locals() {
        let mut ow = ObjectWorld::new();
        ow.bind("caller_var", n(1.0));
        ow.push_function_frame(Arc::new(HashMap::new()));
        let err = ow.reassign("caller_var", n(2.0)).unwrap_err();
        assert!(err.contains("inside function"), "got: {}", err);
    }

    #[test]
    fn reassign_undefined_errors() {
        let mut ow = ObjectWorld::new();
        let err = ow.reassign("nope", n(1.0)).unwrap_err();
        assert!(err.contains("not defined"), "got: {}", err);
    }

    #[test]
    fn nested_block_reassign_walks_to_declaring_frame() {
        let mut ow = ObjectWorld::new();
        ow.bind("sum", n(0.0));
        ow.push_frame(FrameKind::Block);
        ow.push_frame(FrameKind::Block);
        ow.reassign("sum", n(6.0)).unwrap();
        ow.pop_frame();
        ow.pop_frame();
        assert_eq!(ow.lookup("sum"), Some(&n(6.0)));
    }

    #[test]
    fn snapshot_visible_flattens_with_inner_shadowing() {
        let mut ow = ObjectWorld::new();
        ow.bind("a", n(1.0));
        ow.bind("b", n(2.0));
        ow.push_frame(FrameKind::Block);
        ow.bind("b", n(20.0)); // shadows
        ow.bind("c", n(3.0));
        let snap = ow.snapshot_visible();
        assert_eq!(snap.get("a"), Some(&n(1.0)));
        assert_eq!(snap.get("b"), Some(&n(20.0))); // inner wins
        assert_eq!(snap.get("c"), Some(&n(3.0)));
    }

    #[test]
    fn snapshot_visible_stops_at_function_barrier() {
        let mut ow = ObjectWorld::new();
        ow.bind("caller", n(1.0));
        let mut captured = HashMap::new();
        captured.insert("cap".to_string(), n(2.0));
        ow.push_function_frame(Arc::new(captured));
        ow.bind("inner", n(3.0));
        let snap = ow.snapshot_visible();
        assert_eq!(snap.get("inner"), Some(&n(3.0)));
        assert_eq!(snap.get("cap"), Some(&n(2.0)));
        assert_eq!(snap.get("caller"), None);
    }

    #[test]
    fn reassign_captured_binding_shadows_shared_snapshot_in_current_call() {
        let mut ow = ObjectWorld::new();
        let mut captured = HashMap::new();
        captured.insert("cap".to_string(), n(2.0));
        ow.push_function_frame(Arc::new(captured));
        ow.reassign("cap", n(5.0)).unwrap();
        assert_eq!(ow.lookup("cap"), Some(&n(5.0)));
    }

    #[test]
    fn pop_frame_does_not_pop_root() {
        let mut ow = ObjectWorld::new();
        let depth0 = ow.frame_depth();
        ow.pop_frame();
        ow.pop_frame();
        assert_eq!(ow.frame_depth(), depth0);
    }

    #[test]
    fn bind_in_inner_frame_shadows_outer_for_lookup() {
        let mut ow = ObjectWorld::new();
        ow.bind("x", n(1.0));
        ow.push_frame(FrameKind::Block);
        ow.bind("x", n(2.0));
        assert_eq!(ow.lookup("x"), Some(&n(2.0)));
        ow.pop_frame();
        assert_eq!(ow.lookup("x"), Some(&n(1.0)));
    }
}

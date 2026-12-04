//! The VM (meowbyte slices D and E): a register machine over [`Proto`]s.
//!
//! One register file per session; a call's frame is the window starting
//! right after the callee's register, where the arguments already are.
//! Captured locals follow Lua: an upvalue is *open* (a register index)
//! while its frame runs, and `CLOSE` or a return copies the value into the
//! upvalue (*closed*).
//!
//! Arithmetic on numbers runs natively; other operand types fall back to the
//! tree walker's `binary_values`, so both evaluators agree on every case.
use std::collections::HashMap;
use std::sync::Arc;

use super::chunk::{Constant, OpCode, Proto, decode};
use super::host_calls::{HostLink, require};
use crate::host::{CallbackHandle, ComponentHandle};
use super::compile::compile;
use super::convert::{from_host, to_host};
use super::heap::{Closure, Heap, HeapObject, Upvalue};
use super::resolve::Builtin;
use super::value::{Handle, VmValue};
use crate::ast::BinOpKind;
use crate::object::Value;
use crate::{MeowMeowParser, MeowMeowTokenizer};

/// Deepest call nesting before a script is stopped.
const MAX_FRAMES: usize = 10_000;

/// Objects marked or slots swept per incremental collection step (after
/// each evaluation and callback), plus twice what was allocated since the
/// last step.
const GC_STEP: usize = 2048;

/// The most time one collection step takes (unless the heap is outgrowing
/// collection): interceptor makes 7 callbacks per frame, so at most about
/// 0.35 ms of collection per frame.
const GC_STEP_TIME: std::time::Duration = std::time::Duration::from_micros(50);

/// With many callbacks a frame (dozens, in a fight), steps share a budget:
/// at most GC_WINDOW_BUDGET of collection per GC_WINDOW of wall time (about
/// a frame), unless the heap is outgrowing collection.
const GC_WINDOW: std::time::Duration = std::time::Duration::from_millis(11);
const GC_WINDOW_BUDGET: std::time::Duration = std::time::Duration::from_micros(400);

pub(crate) struct Frame {
    closure: Handle,
    /// Index into `Vm::modules`: whose slots GETMODULE/SETMODULE use.
    module: usize,
    proto: Arc<Proto>,
    pc: usize,
    base: usize,
    /// Where the caller wants the result (absolute register); `None` for
    /// the program's main function.
    return_to: Option<usize>,
}

/// One module's top-level variables. Module 0 is the session's own program
/// (every `eval` adds to it); imported modules follow, one per source.
struct Module {
    source: Option<crate::SourceId>,
    slot_names: Vec<String>,
    values: Vec<VmValue>,
    exports: Vec<String>,
    /// Exported trees as written, before registration (`import ast`).
    templates: HashMap<String, Handle>,
    /// Trees its top level emitted while it was imported (positional imports).
    sequence: Vec<Handle>,
    /// Registered instances of `sequence` entries, once imported.
    live_sequence: HashMap<usize, VmValue>,
}

impl Module {
    fn new(source: Option<crate::SourceId>, slot_names: Vec<String>, exports: Vec<String>) -> Self {
        Module {
            source,
            values: vec![VmValue::Null; slot_names.len()],
            slot_names,
            exports,
            templates: HashMap::new(),
            sequence: Vec::new(),
            live_sequence: HashMap::new(),
        }
    }
}

/// A session on the VM: its heap, module slots and registers persist across
/// [`Vm::eval`] calls, like a tree-walker session's top-level scope.
pub struct Vm {
    pub(super) heap: Heap,
    modules: Vec<Module>,
    module_ids: HashMap<crate::SourceId, usize>,
    pub(super) registers: Vec<VmValue>,
    /// Open upvalues: (absolute register, upvalue handle), any order.
    open_upvalues: Vec<(usize, Handle)>,
    /// The session's runtime: how to parse (component and namespace names)
    /// and which names the host provides. `None`: any uppercase name is a
    /// component and the host provides nothing.
    runtime: Option<crate::Runtime>,
    /// Callbacks the host can invoke (`on(...)` handlers), by handle.
    pub(super) callbacks: HashMap<CallbackHandle, VmValue>,
    /// Script fields set on live components (`node.state = ...`).
    pub(super) component_fields: HashMap<ComponentHandle, HashMap<Box<str>, VmValue>>,
    /// Nonzero while an imported module's top level runs: its expression
    /// statements' trees are not emitted (as the tree walker's module depth).
    importing: usize,
    /// The keyframe pass a deferred body runs in (`PHASEGUARD`).
    phase: crate::CallbackPhase,
    /// The current GC_WINDOW's start and the collection time spent in it.
    gc_window: Option<(std::time::Instant, std::time::Duration)>,
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

impl Vm {
    pub fn new() -> Self {
        Self::create(None)
    }

    /// A VM that parses and resolves names as `runtime` does.
    pub fn with_runtime(runtime: crate::Runtime) -> Self {
        Self::create(Some(runtime))
    }

    fn create(runtime: Option<crate::Runtime>) -> Self {
        Vm {
            heap: Heap::new(),
            modules: vec![Module::new(None, Vec::new(), Vec::new())],
            module_ids: HashMap::new(),
            registers: Vec::new(),
            open_upvalues: Vec::new(),
            runtime,
            callbacks: HashMap::new(),
            component_fields: HashMap::new(),
            importing: 0,
            phase: crate::CallbackPhase::All,
            gc_window: None,
        }
    }

    pub fn has_callback(&self, handle: CallbackHandle) -> bool {
        self.callbacks.contains_key(&handle)
    }

    pub fn release_callback(&mut self, handle: CallbackHandle) -> bool {
        self.callbacks.remove(&handle).is_some()
    }

    /// Drop script fields of components the host no longer has.
    pub(crate) fn retain_component_fields(&mut self, live: impl Fn(ComponentHandle) -> bool) {
        self.component_fields.retain(|id, _| live(*id));
    }

    pub(crate) fn field_components(&self) -> Vec<ComponentHandle> {
        self.component_fields.keys().copied().collect()
    }

    /// One incremental collection step. Between evaluations and callbacks
    /// no register is live: the roots are module slots, module templates and
    /// trees, retained callbacks and component fields.
    fn collect_garbage(&mut self) {
        // Diagnostics: MMS_VM_GC=0 never collects; MMS_VM_GC_TRACE=1 prints
        // steps slower than 0.2 ms.
        static SETTINGS: std::sync::OnceLock<(bool, bool)> = std::sync::OnceLock::new();
        let (enabled, trace) = *SETTINGS.get_or_init(|| {
            let flag = |name: &str| std::env::var_os(name).map(|value| value != "0");
            (flag("MMS_VM_GC").unwrap_or(true), flag("MMS_VM_GC_TRACE").unwrap_or(false))
        });
        if !enabled {
            return;
        }
        let now = std::time::Instant::now();
        let behind = self.heap.behind();
        let mut step_time = GC_STEP_TIME;
        if !behind {
            let (start, spent) = match self.gc_window {
                Some((start, spent)) if now.duration_since(start) < GC_WINDOW => (start, spent),
                _ => (now, std::time::Duration::ZERO),
            };
            self.gc_window = Some((start, spent));
            if spent >= GC_WINDOW_BUDGET {
                return;
            }
            step_time = step_time.min(GC_WINDOW_BUDGET - spent);
        }
        let started = trace.then_some(now);
        let before = trace.then(|| self.heap.phase_name());
        let (heap, modules, callbacks, fields) =
            (&mut self.heap, &self.modules, &self.callbacks, &self.component_fields);
        let mut roots = || -> Vec<VmValue> {
            modules
                .iter()
                .flat_map(|module| {
                    module
                        .values
                        .iter()
                        .copied()
                        .chain(module.templates.values().map(|handle| VmValue::Tree(*handle)))
                        .chain(module.sequence.iter().map(|handle| VmValue::Tree(*handle)))
                        .chain(module.live_sequence.values().copied())
                })
                .chain(callbacks.values().copied())
                .chain(fields.values().flat_map(|fields| fields.values().copied()))
                .collect()
        };
        // Steps after callbacks stop after GC_STEP_TIME, unless the heap is
        // outgrowing collection; a frame with many callbacks then still pays
        // only a bounded total.
        let deadline = (!behind).then(|| now + step_time);
        heap.step_until(GC_STEP, deadline, &mut roots);
        if let Some((_, spent)) = self.gc_window.as_mut() {
            *spent += now.elapsed();
        }
        if let (Some(started), Some(before)) = (started, before) {
            let elapsed = started.elapsed();
            if elapsed.as_secs_f64() > 0.0002 {
                eprintln!(
                    "[mms vm gc] step {:.3} ms: {before} -> {} ({} live)",
                    elapsed.as_secs_f64() * 1000.0,
                    self.heap.phase_name(),
                    self.heap.live_objects()
                );
            }
        }
    }

    pub fn heap(&self) -> &Heap {
        &self.heap
    }

    /// Compile and run `source`. Returns the value of the last top-level
    /// expression statement, as plain data (like the tree walker's
    /// `Evaluation::value`).
    pub fn eval(&mut self, source: &str) -> Result<Option<Value>, String> {
        self.eval_linked(source, None, None)
    }

    /// `eval` with a host session behind it (see `Session::use_vm`).
    /// `source_id` is the program's identity, which relative imports resolve
    /// against.
    pub(crate) fn eval_linked(
        &mut self,
        source: &str,
        source_id: Option<crate::SourceId>,
        mut link: Option<HostLink<'_>>,
    ) -> Result<Option<Value>, String> {
        if source_id.is_some() {
            self.modules[0].source = source_id;
        }
        let (proto, has_result) = self.compile(source)?;
        let closure = self.heap.alloc(HeapObject::Closure(Closure { proto, module: 0, upvalues: Vec::new() }));
        let frame = self.enter(closure, &[])?;
        let result = self.execute(vec![frame], &mut link);
        self.registers.clear();
        self.open_upvalues.clear();
        let result = result.and_then(|value| to_host(&self.heap, value));
        self.collect_garbage();
        let value = result?;
        Ok(has_result.then_some(value))
    }

    /// Run a retained callback with `args`; the result is plain data.
    pub(crate) fn invoke_callback(
        &mut self,
        handle: CallbackHandle,
        args: Vec<Value>,
        link: Option<HostLink<'_>>,
    ) -> Result<Value, String> {
        self.invoke_callback_in_phase(handle, args, crate::CallbackPhase::All, link)
    }

    /// One keyframe pass of a deferred body: its top-level statements are
    /// split between the audio and visual passes (`PHASEGUARD`).
    pub(crate) fn invoke_callback_in_phase(
        &mut self,
        handle: CallbackHandle,
        args: Vec<Value>,
        phase: crate::CallbackPhase,
        mut link: Option<HostLink<'_>>,
    ) -> Result<Value, String> {
        self.phase = phase;
        let VmValue::Function(closure) = *self.callbacks.get(&handle).ok_or("callback is no longer retained")? else {
            return Err("callback is not callable".into());
        };
        let args: Vec<VmValue> = args.into_iter().map(|arg| from_host(&mut self.heap, arg)).collect();
        let frame = self.enter(closure, &args)?;
        let result = self.execute(vec![frame], &mut link);
        self.phase = crate::CallbackPhase::All;
        self.registers.clear();
        self.open_upvalues.clear();
        let result = result.and_then(|value| to_host(&self.heap, value));
        self.collect_garbage();
        result
    }

    /// A frame for `closure` at the bottom of the register file, with `args`
    /// as its parameters.
    fn enter(&mut self, closure: Handle, args: &[VmValue]) -> Result<Frame, String> {
        let proto = Arc::clone(&self.closure(closure)?.proto);
        self.registers.clear();
        self.ensure_registers((proto.max_registers as usize).max(args.len()));
        let params = proto.params as usize;
        for (index, arg) in args.iter().take(params).enumerate() {
            self.registers[index] = *arg;
        }
        let module = self.closure(closure)?.module as usize;
        Ok(Frame { closure, module, proto, pc: 0, base: 0, return_to: None })
    }

    /// The compiled program, for tests and debugging (`vm::chunk::disassemble`).
    pub fn compile_only(&self, source: &str) -> Result<Arc<Proto>, String> {
        let program = self.parse(source)?;
        let provided = |name: &str| self.runtime.as_ref().is_some_and(|runtime| runtime.provides_name(name));
        let catalog = self.catalog();
        Ok(compile(&program, source, &self.modules[0].slot_names, &provided, catalog.as_deref())?.main)
    }

    fn parse(&self, source: &str) -> Result<crate::ast::BlockStatement, String> {
        match &self.runtime {
            Some(runtime) => runtime.parse_program_block(source).map_err(super::message),
            None => parse(source),
        }
    }

    fn compile(&mut self, source: &str) -> Result<(Arc<Proto>, bool), String> {
        let program = self.parse(source)?;
        let provided = |name: &str| self.runtime.as_ref().is_some_and(|runtime| runtime.provides_name(name));
        let catalog = self.catalog();
        let compiled = compile(&program, source, &self.modules[0].slot_names, &provided, catalog.as_deref())?;
        let session = &mut self.modules[0];
        session.slot_names = compiled.module_slots;
        session.values.resize(session.slot_names.len(), VmValue::Null);
        session.exports.extend(compiled.exports);
        Ok((compiled.main, compiled.has_result))
    }

    /// The module `specifier` names, relative to module `importer`: loaded
    /// through the host and run the first time, then cached by identity.
    fn import_module(&mut self, importer: usize, specifier: &str, link: &mut Option<HostLink<'_>>) -> Result<usize, String> {
        let from = self.modules[importer].source.clone();
        let host = require(link, "imports")?;
        let response = self.dispatch(host, crate::HostRequest::LoadSource { importer: from, specifier: specifier.into() })?;
        let crate::HostResponse::Source(loaded) = response else {
            return Err("host returned a non-source response".into());
        };
        if let Some(index) = self.module_ids.get(&loaded.identity) {
            return Ok(*index);
        }
        let in_module = |error: String| format!("in {}: {error}", loaded.identity.as_str());
        let program = self.parse(&loaded.source).map_err(in_module)?;
        let provided = |name: &str| self.runtime.as_ref().is_some_and(|runtime| runtime.provides_name(name));
        let catalog = self.catalog();
        let compiled = compile(&program, &loaded.source, &[], &provided, catalog.as_deref()).map_err(in_module)?;
        let index = self.modules.len();
        self.modules.push(Module::new(Some(loaded.identity.clone()), compiled.module_slots, compiled.exports));
        self.module_ids.insert(loaded.identity.clone(), index);
        // Run its top level above the importer's registers.
        let closure = self.heap.alloc(HeapObject::Closure(Closure {
            proto: compiled.main,
            module: index as u32,
            upvalues: Vec::new(),
        }));
        let base = self.registers.len();
        let proto = Arc::clone(&self.closure(closure)?.proto);
        self.ensure_registers(base + proto.max_registers as usize);
        let frame = Frame { closure, module: index, proto, pc: 0, base, return_to: None };
        self.importing += 1;
        let result = self.execute(vec![frame], link);
        self.importing -= 1;
        self.registers.truncate(base);
        result.map_err(in_module)?;
        Ok(index)
    }

    fn closure(&self, handle: Handle) -> Result<&Closure, String> {
        match self.heap.get(handle) {
            Some(HeapObject::Closure(closure)) => Ok(closure),
            _ => Err("stale closure".into()),
        }
    }

    fn execute(&mut self, mut frames: Vec<Frame>, link: &mut Option<HostLink<'_>>) -> Result<VmValue, String> {
        loop {
            let frame = frames.last_mut().expect("a frame is running");
            let Some(&instruction) = frame.proto.code.get(frame.pc) else {
                return Err("ran past the end of a function".into());
            };
            let pc = frame.pc;
            frame.pc += 1;
            match self.step(&mut frames, instruction, link) {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => {}
                Err(error) => {
                    let frame = frames.last().expect("a frame is running");
                    return Err(match frame.proto.line_of(pc) {
                        Some(line) => format!("line {line}: {error}"),
                        None => error,
                    });
                }
            }
        }
    }

    fn ensure_registers(&mut self, len: usize) {
        if self.registers.len() < len {
            self.registers.resize(len, VmValue::Null);
        }
    }

    /// Run one instruction; `Some` when the main function returns.
    fn step(
        &mut self,
        frames: &mut Vec<Frame>,
        instruction: u32,
        link: &mut Option<HostLink<'_>>,
    ) -> Result<Option<VmValue>, String> {
        let d = decode(instruction).map_err(|byte| format!("invalid opcode {byte}"))?;
        let frame = frames.last().expect("a frame is running");
        let base = frame.base;
        let r = |n: u8| base + n as usize;
        match d.op {
            OpCode::Move => self.registers[r(d.a)] = self.registers[r(d.b)],
            OpCode::LoadK => {
                let value = self.constant(&frame.proto.constants[d.bx as usize]);
                self.registers[r(d.a)] = value;
            }
            OpCode::LoadNull => self.registers[r(d.a)] = VmValue::Null,
            OpCode::LoadBool => self.registers[r(d.a)] = VmValue::Bool(d.b != 0),
            OpCode::GetUpval => {
                let handle = self.closure(frame.closure)?.upvalues[d.b as usize];
                self.registers[r(d.a)] = match self.heap.get(handle) {
                    Some(HeapObject::Upvalue(Upvalue::Open(index))) => self.registers[*index],
                    Some(HeapObject::Upvalue(Upvalue::Closed(value))) => *value,
                    _ => return Err("stale upvalue".into()),
                };
            }
            OpCode::SetUpval => {
                let handle = self.closure(frame.closure)?.upvalues[d.b as usize];
                let value = self.registers[r(d.a)];
                self.heap.barrier(value);
                match self.heap.get_mut(handle) {
                    Some(HeapObject::Upvalue(Upvalue::Open(index))) => {
                        let index = *index;
                        self.registers[index] = value;
                    }
                    Some(HeapObject::Upvalue(Upvalue::Closed(slot))) => *slot = value,
                    _ => return Err("stale upvalue".into()),
                }
            }
            OpCode::GetModule => self.registers[r(d.a)] = self.modules[frame.module].values[d.bx as usize],
            OpCode::SetModule => {
                let module = frame.module;
                self.modules[module].values[d.bx as usize] = self.registers[r(d.a)];
            }
            OpCode::ImportModule => {
                let Constant::String(specifier) = &frame.proto.constants[d.bx as usize] else {
                    return Err("import specifier constant missing".into());
                };
                let (specifier, importer) = (specifier.clone(), frame.module);
                let index = self.import_module(importer, &specifier, link)?;
                self.registers[r(d.a)] = VmValue::Number(index as f64);
            }
            OpCode::GetExport => {
                let VmValue::Number(index) = self.registers[r(d.b)] else {
                    return Err("import lost its module".into());
                };
                let name = self.key(&frame.proto, d.c)?;
                let module = &self.modules[index as usize];
                let source = module.source.as_ref().map_or("<session>", |id| id.as_str()).to_string();
                let value = module
                    .exports
                    .iter()
                    .any(|export| **export == *name)
                    .then(|| module.slot_names.iter().position(|slot| **slot == *name))
                    .flatten()
                    .map(|slot| module.values[slot])
                    .ok_or_else(|| format!("import item for '{name}' is unavailable from '{source}'"))?;
                self.registers[r(d.a)] = value;
            }
            OpCode::GetBuiltin => self.registers[r(d.a)] = VmValue::Builtin(Builtin::ALL[d.bx as usize]),
            OpCode::NewTable => {
                let handle = self.heap.alloc(HeapObject::Table(Default::default()));
                self.registers[r(d.a)] = VmValue::Table(handle);
            }
            OpCode::NewArray => {
                let items = self.registers[r(d.a) + 1..r(d.a) + 1 + d.b as usize].to_vec();
                let handle = self.heap.alloc(HeapObject::Array(items));
                self.registers[r(d.a)] = VmValue::Array(handle);
            }
            OpCode::Append => {
                let value = self.registers[r(d.b)];
                self.heap.barrier(value);
                match self.registers[r(d.a)] {
                    VmValue::Array(handle) => self.array_mut(handle)?.push(value),
                    _ => return Err("append needs an array".into()),
                }
            }
            OpCode::GetField => {
                let key = self.key(&frame.proto, d.c)?;
                let value = self.get_field(self.registers[r(d.b)], &key, link)?;
                self.registers[r(d.a)] = value;
            }
            OpCode::SetField => {
                let key = self.key(&frame.proto, d.b)?;
                let value = self.registers[r(d.c)];
                self.set_field(self.registers[r(d.a)], key, value, link)?;
            }
            OpCode::GetIndex => {
                let value = self.get_index(self.registers[r(d.b)], self.registers[r(d.c)], link)?;
                self.registers[r(d.a)] = value;
            }
            OpCode::SetIndex => {
                let (base_value, index, value) = (self.registers[r(d.a)], self.registers[r(d.b)], self.registers[r(d.c)]);
                self.set_index(base_value, index, value, link)?;
            }
            OpCode::Add | OpCode::Sub | OpCode::Mul | OpCode::Div | OpCode::Rem | OpCode::Lt | OpCode::Le => {
                let (a, b) = (self.registers[r(d.b)], self.registers[r(d.c)]);
                self.registers[r(d.a)] = self.arithmetic(d.op, a, b)?;
            }
            OpCode::Eq | OpCode::Ne => {
                let equal = self.equal(self.registers[r(d.b)], self.registers[r(d.c)]);
                self.registers[r(d.a)] = VmValue::Bool(equal == (d.op == OpCode::Eq));
            }
            OpCode::Neg => {
                self.registers[r(d.a)] = match self.registers[r(d.b)] {
                    VmValue::Number(n) => VmValue::Number(-n),
                    VmValue::Dimension { value, unit } => VmValue::Dimension { value: -value, unit },
                    _ => return Err("invalid unary operand".into()),
                };
            }
            OpCode::Not => self.registers[r(d.a)] = VmValue::Bool(!self.registers[r(d.b)].truthy()),
            OpCode::Jmp => self.jump(frames, d.sbx),
            OpCode::JmpIfFalse => {
                if !self.registers[r(d.a)].truthy() {
                    self.jump(frames, d.sbx);
                }
            }
            OpCode::JmpIfTrue => {
                if self.registers[r(d.a)].truthy() {
                    self.jump(frames, d.sbx);
                }
            }
            OpCode::Call => {
                let callee = self.registers[r(d.a)];
                self.call(frames, link, callee, r(d.a) + 1, d.b as usize, r(d.a))?;
            }
            OpCode::Invoke => self.invoke(frames, link, r(d.a), d.b as usize)?,
            OpCode::Query => {
                let scope = self.registers[r(d.b)];
                // As in the tree walker, anything but a component queries the world.
                let scope = self.scope_of(scope).unwrap_or(None);
                let selector = match self.registers[r(d.c)] {
                    VmValue::Str(handle) => self.heap.string(handle).unwrap_or_default().to_string(),
                    other => crate::evaluator::value_text(&self.plain(other)),
                };
                let link = require(link, "->")?;
                self.registers[r(d.a)] = self.host_query(link, scope, selector, false)?;
            }
            OpCode::Return => {
                let value = if d.b == 1 { self.registers[r(d.a)] } else { VmValue::Null };
                let finished = frames.pop().expect("a frame is running");
                self.close_upvalues(finished.base);
                match finished.return_to {
                    Some(at) if !frames.is_empty() => self.registers[at] = value,
                    _ => return Ok(Some(value)),
                }
            }
            OpCode::Closure => {
                let child = Arc::clone(&frame.proto.protos[d.bx as usize]);
                let parent = self.closure(frame.closure)?.upvalues.clone();
                let mut upvalues = Vec::with_capacity(child.upvalues.len());
                for desc in &child.upvalues {
                    upvalues.push(if desc.from_parent_local {
                        self.open_upvalue(base + desc.index as usize)
                    } else {
                        parent[desc.index as usize]
                    });
                }
                let module = frame.module as u32;
                let handle = self.heap.alloc(HeapObject::Closure(Closure { proto: child, module, upvalues }));
                self.registers[r(d.a)] = VmValue::Function(handle);
            }
            OpCode::Close => self.close_upvalues(r(d.a)),
            OpCode::IterPrep => {
                let items = match self.registers[r(d.a)] {
                    VmValue::Array(handle) => self.array(handle)?.clone(),
                    other => return Err(format!("for/in expected array, got {:?}", self.plain(other))),
                };
                let copy = self.heap.alloc(HeapObject::Array(items));
                self.registers[r(d.a)] = VmValue::Array(copy);
                self.registers[r(d.a) + 1] = VmValue::Number(0.0);
            }
            OpCode::IterNext => {
                let VmValue::Array(handle) = self.registers[r(d.a)] else {
                    return Err("iterator lost its array".into());
                };
                let VmValue::Number(index) = self.registers[r(d.a) + 1] else {
                    return Err("iterator lost its index".into());
                };
                let item = self.array(handle)?.get(index as usize).copied();
                match item {
                    Some(item) => {
                        self.registers[r(d.a) + 2] = item;
                        self.registers[r(d.a) + 1] = VmValue::Number(index + 1.0);
                    }
                    None => self.jump(frames, d.sbx),
                }
            }
            OpCode::MakeRecord => {
                let mut fields = std::collections::BTreeMap::new();
                for i in 0..d.b as usize {
                    let name = self.registers[r(d.a) + 1 + 2 * i];
                    let tag = self.registers[r(d.a) + 2 + 2 * i];
                    let (VmValue::Str(name), VmValue::TypeTag(tag)) = (name, tag) else {
                        return Err("record type fields must be type tags".into());
                    };
                    let name = self.heap.string(name).ok_or("stale string")?.to_string();
                    fields.insert(name, tag);
                }
                let record = Value::RecordType(crate::types::RecordType(fields));
                self.registers[r(d.a)] = from_host(&mut self.heap, record);
            }
            OpCode::Tree => {
                let Constant::String(component) = &frame.proto.constants[d.bx as usize] else {
                    return Err("component type constant missing".into());
                };
                let tree = crate::object::MaterializedCE {
                    component_type: component.to_string(),
                    component_property_assignment_only: false,
                    constructor: crate::object::MaterializedConstructor { name: None, operation_id: None, arguments: Vec::new() },
                    initializer_calls: Vec::new(),
                    properties: Vec::new(),
                    positionals: Vec::new(),
                    deferred_block: None,
                    deferred_callback: None,
                    deferred_callback_effect_profile: None,
                    children: Vec::new(),
                };
                let handle = self.heap.alloc(HeapObject::Tree(Box::new(tree)));
                self.registers[r(d.a)] = VmValue::Tree(handle);
            }
            OpCode::TreeOp => {
                let name = self.string_key(self.registers[r(d.a) + 1]).ok_or("tree operation name missing")?;
                let args = self.registers[r(d.a) + 2..r(d.a) + 2 + d.b as usize].to_vec();
                self.tree_op(r(d.a), &name, &args, d.c, link)?;
            }
            OpCode::TreeAdd => {
                let value = self.registers[r(d.b)];
                self.tree_add(self.registers[r(d.a)], value)?;
            }
            OpCode::TreeDefer => {
                let profile = frame.proto.effect_profiles[d.c as usize];
                let closure = self.registers[r(d.b)];
                let tree = self.registers[r(d.a)];
                let host = require(link, "deferred component bodies")?;
                let callback = host.context.allocate_callback();
                let session = host.context.session_handle();
                self.callbacks.insert(callback, closure);
                let tree = self.tree_mut(tree)?;
                tree.deferred_callback = Some(crate::SessionCallbackRef { session, callback });
                tree.deferred_callback_effect_profile = Some(profile);
            }
            OpCode::TreeEnd => {
                let tree = self.registers[r(d.a)];
                self.finish_tree(tree)?;
            }
            OpCode::Live => {
                let value = self.registers[r(d.a)];
                self.registers[r(d.a)] = self.live(value, link)?;
            }
            OpCode::StmtValue => {
                let value = self.registers[r(d.a)];
                if let (VmValue::Tree(handle), true) = (value, self.importing > 0) {
                    let module = frame.module;
                    self.modules[module].sequence.push(handle);
                }
                self.registers[r(d.a)] = self.statement_value(value, link)?;
            }
            OpCode::GetFieldR => {
                let key = self.string_key(self.registers[r(d.c)]).ok_or("field name register lost its name")?;
                let value = self.get_field(self.registers[r(d.b)], &key, link)?;
                self.registers[r(d.a)] = value;
            }
            OpCode::SetFieldR => {
                let key = self.string_key(self.registers[r(d.b)]).ok_or("field name register lost its name")?;
                let value = self.registers[r(d.c)];
                self.set_field(self.registers[r(d.a)], key, value, link)?;
            }
            OpCode::Template => {
                if let VmValue::Tree(handle) = self.registers[r(d.a)] {
                    let name = self.string_key(self.registers[r(d.b)]).ok_or("template name lost")?;
                    let copy = self.copy_tree(handle)?;
                    let module = frame.module;
                    self.modules[module].templates.insert(name.to_string(), copy);
                }
            }
            OpCode::GetTemplate => {
                let VmValue::Number(index) = self.registers[r(d.b)] else {
                    return Err("import lost its module".into());
                };
                let name = self.key(&frame.proto, d.c)?;
                let module = &self.modules[index as usize];
                let template = module.templates.get(&*name).copied().ok_or_else(|| {
                    format!(
                        "import ast item '{name}' from '{}' is not a component template",
                        module.source.as_ref().map_or("<session>", |id| id.as_str())
                    )
                })?;
                self.registers[r(d.a)] = VmValue::Tree(self.copy_tree(template)?);
            }
            OpCode::GetPositional | OpCode::GetPositionalAst => {
                let VmValue::Number(index) = self.registers[r(d.b)] else {
                    return Err("import lost its module".into());
                };
                let (module, position) = (index as usize, d.c as usize);
                let source = self.modules[module].source.as_ref().map_or("<session>", |id| id.as_str()).to_string();
                let unavailable = || format!("import item {position} is unavailable from '{source}'");
                if d.op == OpCode::GetPositional
                    && let Some(live) = self.modules[module].live_sequence.get(&position)
                {
                    self.registers[r(d.a)] = *live;
                } else {
                    let tree = *self.modules[module].sequence.get(position).ok_or_else(unavailable)?;
                    let copy = VmValue::Tree(self.copy_tree(tree)?);
                    self.registers[r(d.a)] = if d.op == OpCode::GetPositional {
                        // One live instance per import, kept for later imports.
                        let live = self.live(copy, link)?;
                        self.modules[module].live_sequence.insert(position, live);
                        live
                    } else {
                        copy
                    };
                }
            }
            OpCode::PhaseGuard => {
                let audio = match d.a {
                    255 => true,
                    254 => false,
                    register => matches!(
                        self.registers[r(register)],
                        VmValue::Component { kind, .. }
                            if matches!(self.heap.component_type(kind), "AudioClip" | "AudioOscillator" | "AudioGain")
                    ),
                };
                let skip = match self.phase {
                    crate::CallbackPhase::All => false,
                    crate::CallbackPhase::Audio => !audio,
                    crate::CallbackPhase::Visual => audio,
                };
                if skip {
                    self.jump(frames, d.sbx);
                }
            }
            OpCode::Fail => {
                return Err(match &frame.proto.constants[d.bx as usize] {
                    Constant::String(message) => message.to_string(),
                    other => format!("{other:?}"),
                });
            }
        }
        Ok(None)
    }

    fn jump(&self, frames: &mut [Frame], offset: i32) {
        let frame = frames.last_mut().expect("a frame is running");
        frame.pc = (frame.pc as i64 + offset as i64) as usize;
    }

    fn constant(&mut self, constant: &Constant) -> VmValue {
        match constant {
            Constant::Number(n) => VmValue::Number(*n),
            Constant::String(text) => VmValue::Str(self.heap.intern(text)),
            Constant::Dimension(value, unit) => VmValue::Dimension { value: *value, unit: *unit },
            Constant::Symbol(name) => VmValue::Symbol(self.heap.intern(name)),
            Constant::TypeTag(tag) => VmValue::TypeTag(*tag),
        }
    }

    fn key(&self, proto: &Proto, index: u8) -> Result<Box<str>, String> {
        match proto.constants.get(index as usize) {
            Some(Constant::String(key)) => Ok(key.clone()),
            _ => Err("field name constant missing".into()),
        }
    }

    fn array(&self, handle: Handle) -> Result<&Vec<VmValue>, String> {
        match self.heap.get(handle) {
            Some(HeapObject::Array(items)) => Ok(items),
            _ => Err("stale array".into()),
        }
    }

    fn array_mut(&mut self, handle: Handle) -> Result<&mut Vec<VmValue>, String> {
        match self.heap.get_mut(handle) {
            Some(HeapObject::Array(items)) => Ok(items),
            _ => Err("stale array".into()),
        }
    }

    /// `value` as the tree walker's plain value, for messages and the
    /// shared semantics helpers.
    fn plain(&self, value: VmValue) -> Value {
        to_host(&self.heap, value).unwrap_or(Value::Identifier("<function>".into()))
    }

    fn get_field(&mut self, base: VmValue, key: &str, link: &mut Option<HostLink<'_>>) -> Result<VmValue, String> {
        match base {
            VmValue::Table(handle) => match self.heap.get(handle) {
                Some(HeapObject::Table(fields)) => Ok(fields.get(key).copied().unwrap_or(VmValue::Null)),
                _ => Err("stale table reference".into()),
            },
            VmValue::Builtin(Builtin::Math) => match key {
                "pi" => Ok(VmValue::Number(std::f64::consts::PI)),
                "tau" => Ok(VmValue::Number(std::f64::consts::TAU)),
                "e" => Ok(VmValue::Number(std::f64::consts::E)),
                _ => Err(format!("unknown Math constant '{key}'")),
            },
            VmValue::Opaque(_) => match self.plain(base) {
                Value::RecordType(ty) => Ok(ty.0.get(key).copied().map_or(VmValue::Null, VmValue::TypeTag)),
                other => Err(format!("field access requires a table; receiver was {other:?}")),
            },
            VmValue::Component { handle, .. } => {
                let link = require(link, "component fields")?;
                self.component_field(link, handle, key)
            }
            // `Namespace.child` names a nested namespace.
            VmValue::Symbol(name) => {
                let namespace = self.heap.string(name).unwrap_or_default().to_string();
                let child = format!("{namespace}.{key}");
                match link.as_ref() {
                    Some(link) if link.catalog.has_namespace(&namespace) && link.catalog.has_namespace(&child) => {
                        Ok(VmValue::Symbol(self.heap.intern(&child)))
                    }
                    Some(link) if link.catalog.has_namespace(&namespace) => {
                        Err(format!("unknown namespace table entry '{child}'"))
                    }
                    _ => Err(format!("field access requires a table; receiver was Identifier({namespace:?})")),
                }
            }
            other => Err(format!("field access requires a table; receiver was {:?}", self.plain(other))),
        }
    }

    fn set_field(
        &mut self,
        base: VmValue,
        key: Box<str>,
        value: VmValue,
        link: &mut Option<HostLink<'_>>,
    ) -> Result<(), String> {
        self.heap.barrier(value);
        match base {
            VmValue::Table(handle) => match self.heap.get_mut(handle) {
                Some(HeapObject::Table(fields)) => {
                    fields.insert(key, value);
                    Ok(())
                }
                _ => Err("stale table reference".into()),
            },
            VmValue::Component { handle, .. } => {
                let link = require(link, "component fields")?;
                self.set_component_field(link, handle, key, value)
            }
            _ => Err("field reassignment requires a table".into()),
        }
    }

    fn string_key(&self, value: VmValue) -> Option<Box<str>> {
        match value {
            VmValue::Str(handle) | VmValue::Symbol(handle) => self.heap.string(handle).map(Into::into),
            _ => None,
        }
    }

    fn get_index(&mut self, base: VmValue, index: VmValue, link: &mut Option<HostLink<'_>>) -> Result<VmValue, String> {
        match (base, index) {
            (VmValue::Array(handle), VmValue::Number(index)) => {
                Ok(self.array(handle)?.get(index as usize).copied().unwrap_or(VmValue::Null))
            }
            (VmValue::Table(_) | VmValue::Opaque(_), key) => match self.string_key(key) {
                Some(key) => self.get_field(base, &key, link),
                None => Err("invalid index operation".into()),
            },
            _ => Err("invalid index operation".into()),
        }
    }

    fn set_index(
        &mut self,
        base: VmValue,
        index: VmValue,
        value: VmValue,
        link: &mut Option<HostLink<'_>>,
    ) -> Result<(), String> {
        match (base, index) {
            (VmValue::Array(handle), VmValue::Number(i)) => {
                self.heap.barrier(value);
                let items = self.array_mut(handle)?;
                if i < 0.0 || i.fract() != 0.0 || i as usize >= items.len() {
                    return Err(format!("array index {i} out of range for {} items", items.len()));
                }
                items[i as usize] = value;
                Ok(())
            }
            (VmValue::Table(_), key) => {
                let key = self.string_key(key).ok_or("table key must be a string")?;
                self.set_field(base, key, value, link)
            }
            _ => Err("index reassignment requires a table".into()),
        }
    }

    fn arithmetic(&mut self, op: OpCode, a: VmValue, b: VmValue) -> Result<VmValue, String> {
        if let (VmValue::Number(x), VmValue::Number(y)) = (a, b) {
            return Ok(match op {
                OpCode::Add => VmValue::Number(x + y),
                OpCode::Sub => VmValue::Number(x - y),
                OpCode::Mul => VmValue::Number(x * y),
                OpCode::Div => VmValue::Number(x / y),
                OpCode::Rem => VmValue::Number(x % y),
                OpCode::Lt => VmValue::Bool(x < y),
                OpCode::Le => VmValue::Bool(x <= y),
                _ => unreachable!("arithmetic opcode"),
            });
        }
        // Strings, units and errors: the tree walker's rules.
        let op = match op {
            OpCode::Add => BinOpKind::Add,
            OpCode::Sub => BinOpKind::Sub,
            OpCode::Mul => BinOpKind::Mul,
            OpCode::Div => BinOpKind::Div,
            OpCode::Rem => BinOpKind::Rem,
            OpCode::Lt => BinOpKind::Lt,
            OpCode::Le => BinOpKind::LtEq,
            _ => unreachable!("arithmetic opcode"),
        };
        let result = crate::evaluator::binary_values(&op, self.plain(a), self.plain(b)).map_err(super::message)?;
        Ok(from_host(&mut self.heap, result))
    }

    /// `==`: arrays by contents, strings by text, everything else by value
    /// (a table, closure or opaque value is equal only to itself).
    fn equal(&self, a: VmValue, b: VmValue) -> bool {
        match (a, b) {
            (VmValue::Str(x), VmValue::Str(y)) => x == y || self.heap.string(x) == self.heap.string(y),
            (VmValue::Array(x), VmValue::Array(y)) => {
                if x == y {
                    return true;
                }
                match (self.heap.get(x), self.heap.get(y)) {
                    (Some(HeapObject::Array(xs)), Some(HeapObject::Array(ys))) => {
                        xs.len() == ys.len() && xs.iter().zip(ys).all(|(a, b)| self.equal(*a, *b))
                    }
                    _ => false,
                }
            }
            (VmValue::Component { handle: x, .. }, VmValue::Component { handle: y, .. }) => x == y,
            (VmValue::Opaque(x), VmValue::Opaque(y)) => {
                x == y || matches!((self.heap.get(x), self.heap.get(y)), (Some(HeapObject::Opaque(p)), Some(HeapObject::Opaque(q))) if p == q)
            }
            _ => a == b,
        }
    }

    pub(super) fn call(
        &mut self,
        frames: &mut Vec<Frame>,
        link: &mut Option<HostLink<'_>>,
        callee: VmValue,
        args: usize,
        argc: usize,
        result: usize,
    ) -> Result<(), String> {
        match callee {
            VmValue::Function(handle) => {
                if frames.len() >= MAX_FRAMES {
                    return Err("call stack overflow".into());
                }
                let proto = Arc::clone(&self.closure(handle)?.proto);
                let params = proto.params as usize;
                self.ensure_registers(args + proto.max_registers as usize);
                // Missing arguments are null; extra ones and stale locals
                // from earlier frames are cleared.
                for value in &mut self.registers[args + argc.min(params)..args + proto.max_registers as usize] {
                    *value = VmValue::Null;
                }
                let module = self.closure(handle)?.module as usize;
                frames.push(Frame { closure: handle, module, proto, pc: 0, base: args, return_to: Some(result) });
                Ok(())
            }
            VmValue::Builtin(builtin) => {
                let values = self.registers[args..args + argc].to_vec();
                let value = self.builtin(builtin, &values, link)?;
                self.registers[result] = value;
                Ok(())
            }
            VmValue::Symbol(name) => {
                let name = self.heap.string(name).unwrap_or_default().to_string();
                let values = self.registers[args..args + argc].to_vec();
                self.registers[result] = self.symbol_call(link, &name, None, &values)?;
                Ok(())
            }
            _ => Err("callback is not callable".into()),
        }
    }

    /// `receiver.method(args)`: an array's `push`, a table's function field
    /// (called without the table), or a `Math` function.
    fn invoke(
        &mut self,
        frames: &mut Vec<Frame>,
        link: &mut Option<HostLink<'_>>,
        at: usize,
        argc: usize,
    ) -> Result<(), String> {
        let receiver = self.registers[at];
        let method = self.string_key(self.registers[at + 1]).ok_or("invalid method name")?;
        let args = at + 2;
        match receiver {
            VmValue::Array(handle) if &*method == "push" => {
                if argc != 1 {
                    return Err("push expects exactly one value".into());
                }
                let value = self.registers[args];
                self.heap.barrier(value);
                let items = self.array_mut(handle)?;
                items.push(value);
                let length = items.len();
                self.registers[at] = VmValue::Number(length as f64);
                Ok(())
            }
            VmValue::Table(_) => {
                let callee = self.get_field(receiver, &method, link)?;
                self.call(frames, link, callee, args, argc, at)
            }
            VmValue::Builtin(Builtin::Math) => {
                let values: Vec<Value> = self.registers[args..args + argc].iter().map(|v| self.plain(*v)).collect();
                let result = crate::evaluator::math(&method, &values).map_err(super::message)?;
                self.registers[at] = from_host(&mut self.heap, result);
                Ok(())
            }
            VmValue::Component { handle, kind } => {
                let link = require(link, "component methods")?;
                self.component_method(frames, link, handle, kind, &method, at, args, argc)
            }
            VmValue::Symbol(name) => {
                let name = self.heap.string(name).unwrap_or_default().to_string();
                let values = self.registers[args..args + argc].to_vec();
                self.registers[at] = self.symbol_call(link, &name, Some(&method), &values)?;
                Ok(())
            }
            VmValue::Opaque(_) => match self.plain(receiver) {
                Value::EventBinding(callback) => {
                    let values = self.registers[args..args + argc].to_vec();
                    let link = require(link, "event bindings")?;
                    self.registers[at] = self.event_binding_method(link, callback, &method, &values)?;
                    Ok(())
                }
                other => Err(format!("cannot call method '{method}' on {other:?}")),
            },
            other => Err(format!("cannot call method '{method}' on {:?}", self.plain(other))),
        }
    }

    fn builtin(&mut self, builtin: Builtin, args: &[VmValue], link: &mut Option<HostLink<'_>>) -> Result<VmValue, String> {
        let text = |vm: &Self, value: Option<&VmValue>| match value {
            Some(value) => crate::evaluator::print_text(&vm.plain(*value)),
            None => "null".to_string(),
        };
        match builtin {
            Builtin::Print => {
                println!("[mms] {}", text(self, args.first()));
                Ok(VmValue::Null)
            }
            Builtin::Assert => {
                if args.first().is_some_and(VmValue::truthy) {
                    return Ok(VmValue::Null);
                }
                let message = args.get(1).map_or_else(|| "assertion failed".to_string(), |m| text(self, Some(m)));
                Err(format!("assert failed: {message}"))
            }
            Builtin::Range => {
                let values: Vec<Value> = args.iter().map(|v| self.plain(*v)).collect();
                let range = crate::evaluator::range(&values).map_err(super::message)?;
                Ok(from_host(&mut self.heap, range))
            }
            Builtin::Len => Ok(VmValue::Number(match args.first() {
                Some(VmValue::Array(handle)) => self.array(*handle)?.len(),
                Some(VmValue::Str(handle)) => self.heap.string(*handle).map_or(0, |s| s.chars().count()),
                Some(VmValue::Table(handle)) => match self.heap.get(*handle) {
                    Some(HeapObject::Table(fields)) => fields.len(),
                    _ => 0,
                },
                _ => 0,
            } as f64)),
            Builtin::ByteLen => match args {
                [VmValue::Str(handle)] => Ok(VmValue::Number(self.heap.string(*handle).map_or(0, str::len) as f64)),
                _ => Err("byte_len expects one string".into()),
            },
            Builtin::IsString => match args {
                [value] => Ok(VmValue::Bool(matches!(value, VmValue::Str(_)))),
                _ => Err("is_string expects exactly one argument".into()),
            },
            Builtin::Query | Builtin::QueryAll => {
                let selector = match args.first() {
                    Some(VmValue::Str(handle)) => self.heap.string(*handle).unwrap_or_default().to_string(),
                    _ => return Err("query expects a selector string".into()),
                };
                let link = require(link, builtin.name())?;
                self.host_query(link, None, selector, builtin == Builtin::QueryAll)
            }
            Builtin::On | Builtin::OnGlobal => {
                let link = require(link, builtin.name())?;
                self.register_signal(link, args, builtin == Builtin::OnGlobal)
            }
            Builtin::World | Builtin::Math => Err(format!("'{}' is not callable", builtin.name())),
        }
    }

    fn copy_tree(&mut self, handle: Handle) -> Result<Handle, String> {
        let Some(HeapObject::Tree(tree)) = self.heap.get(handle) else {
            return Err("stale component tree".into());
        };
        let tree = tree.clone();
        Ok(self.heap.alloc(HeapObject::Tree(tree)))
    }

    fn tree_mut(&mut self, tree: VmValue) -> Result<&mut crate::object::MaterializedCE, String> {
        match tree {
            VmValue::Tree(handle) => match self.heap.get_mut(handle) {
                Some(HeapObject::Tree(tree)) => Ok(tree),
                _ => Err("stale component tree".into()),
            },
            _ => Err("not a component tree".into()),
        }
    }

    fn catalog(&self) -> Option<Arc<crate::runtime::Catalog>> {
        self.runtime.as_ref().map(|runtime| Arc::clone(&runtime.catalog))
    }

    /// A constructor (C = 0), builder call (1) or property (2) on the tree
    /// at register `at`, as the tree walker's `materialize` records them.
    fn tree_op(&mut self, at: usize, name: &str, args: &[VmValue], kind: u8, link: &mut Option<HostLink<'_>>) -> Result<(), String> {
        let tree_value = self.registers[at];
        let component = match self.heap.get(tree_value.handle().ok_or("not a component tree")?) {
            Some(HeapObject::Tree(tree)) => tree.component_type.to_lowercase(),
            _ => return Err("stale component tree".into()),
        };
        let catalog = self.catalog();
        let spec = catalog.as_ref().and_then(|catalog| catalog.components.get(&component).cloned());
        let operations = catalog.as_ref().and_then(|catalog| catalog.component_operations.get(&component).cloned());
        let mut values = Vec::with_capacity(args.len());
        for (index, arg) in args.iter().enumerate() {
            // A component-typed constructor argument accepts an inline
            // construction with the identity a `let` would give it.
            let component_arg = kind == 0
                && spec
                    .as_ref()
                    .and_then(|spec| spec.constructors.get(name))
                    .and_then(|signature| signature.arguments.get(index))
                    == Some(&crate::ValueType::Component);
            let arg = if component_arg { self.live(*arg, link)? } else { *arg };
            values.push(to_host(&self.heap, arg)?);
        }
        let lower = name.to_lowercase();
        let tree = self.tree_mut(tree_value)?;
        match kind {
            0 => {
                tree.constructor = crate::object::MaterializedConstructor {
                    operation_id: operations.as_ref().and_then(|ids| ids.constructors.get(&lower).copied()),
                    name: Some(name.to_string()),
                    arguments: values,
                };
            }
            1 => tree.initializer_calls.push(crate::object::MaterializedOperation {
                operation_id: operations.as_ref().and_then(|ids| ids.builder_calls.get(&lower).copied()),
                name: name.to_string(),
                arguments: values,
            }),
            _ => tree.properties.push(crate::object::MaterializedProperty {
                operation_id: operations.as_ref().and_then(|ids| ids.properties.get(&lower).copied()),
                name: name.to_string(),
                value: values.into_iter().next().unwrap_or(Value::Null),
            }),
        }
        Ok(())
    }

    /// A body statement's value joins the tree.
    fn tree_add(&mut self, tree: VmValue, value: VmValue) -> Result<(), String> {
        let child = match value {
            VmValue::Tree(handle) => match self.heap.get(handle) {
                Some(HeapObject::Tree(child)) => Some(crate::object::CeChild::Spawn((**child).clone())),
                _ => return Err("stale component tree".into()),
            },
            VmValue::Component { handle, .. } => Some(crate::object::CeChild::Attach(handle)),
            VmValue::Str(handle) => {
                let text = self.heap.string(handle).unwrap_or_default().to_string();
                self.tree_mut(tree)?.positionals.push(Value::String(text));
                None
            }
            _ => None,
        };
        if let Some(child) = child {
            self.tree_mut(tree)?.children.push(child);
        }
        Ok(())
    }

    /// The end of `materialize`: canonical type name, default constructor,
    /// and the catalog's checks.
    fn finish_tree(&mut self, tree: VmValue) -> Result<(), String> {
        let catalog = self.catalog();
        let tree = self.tree_mut(tree)?;
        let Some(catalog) = catalog else { return Ok(()) };
        let key = tree.component_type.to_lowercase();
        let Some(spec) = catalog.components.get(&key).cloned() else {
            if catalog.component_name_policy == crate::runtime::ComponentNamePolicy::OpenUppercase {
                return Ok(());
            }
            return Err(super::message(crate::evaluator::unknown("component", &tree.component_type, catalog.components.keys().map(String::as_str))));
        };
        let operations = catalog.component_operations.get(&key).cloned();
        tree.component_type = spec.name.clone();
        tree.component_property_assignment_only = spec.body_mode == crate::runtime::ComponentBodyMode::PropsOnly;
        if tree.constructor.name.is_none() {
            tree.constructor.operation_id = operations.as_ref().and_then(|ids| ids.default_constructor);
        }
        let error = super::message;
        if let Some(name) = tree.constructor.name.clone() {
            let signature = spec
                .constructors
                .get(&name)
                .ok_or_else(|| error(crate::evaluator::unknown("constructor", &name, spec.constructors.keys().map(String::as_str))))?;
            crate::evaluator::validate_args(&format!("{}.{}", spec.name, name), signature, &mut tree.constructor.arguments)
                .map_err(error)?;
        }
        for call in &mut tree.initializer_calls {
            let signature = spec.builder_calls.get(&call.name).ok_or_else(|| {
                error(crate::evaluator::unknown("builder call", &call.name, spec.builder_calls.keys().map(String::as_str)))
            })?;
            crate::evaluator::validate_args(&format!("{}.{}", spec.name, call.name), signature, &mut call.arguments)
                .map_err(error)?;
        }
        for property in &tree.properties {
            let Some(ty) = spec.properties.get(&property.name) else {
                if spec.body_mode == crate::runtime::ComponentBodyMode::PropsOnly {
                    continue;
                }
                return Err(error(crate::evaluator::unknown("property", &property.name, spec.properties.keys().map(String::as_str))));
            };
            if !ty.accepts(&property.value) {
                return Err(format!("property '{}.{}' has the wrong value type", spec.name, property.name));
            }
        }
        for (index, value) in tree.positionals.iter().enumerate() {
            let Some(ty) = spec.positional.get(index) else {
                return Err(format!("component '{}' does not accept positional value {}", spec.name, index + 1));
            };
            if !ty.accepts(value) {
                return Err(format!("positional value {} for '{}' has the wrong type", index + 1, spec.name));
            }
        }
        Ok(())
    }

    /// In a session, a tree becomes a registered (detached) component, as
    /// the tree walker's `register_live_component_value`.
    fn live(&mut self, value: VmValue, link: &mut Option<HostLink<'_>>) -> Result<VmValue, String> {
        let (VmValue::Tree(handle), Some(host)) = (value, link.as_mut()) else {
            return Ok(value);
        };
        let Some(HeapObject::Tree(tree)) = self.heap.get(handle) else {
            return Err("stale component tree".into());
        };
        let tree = (**tree).clone();
        let response = self.dispatch(host, crate::HostRequest::RegisterComponent { tree })?;
        self.response_value(response)
    }

    /// An expression statement's value: outside imported modules a tree is
    /// emitted and a live component attached to the world root.
    fn statement_value(&mut self, value: VmValue, link: &mut Option<HostLink<'_>>) -> Result<VmValue, String> {
        match (value, link.as_mut()) {
            (VmValue::Tree(handle), Some(host)) if self.importing == 0 => {
                let Some(HeapObject::Tree(tree)) = self.heap.get(handle) else {
                    return Err("stale component tree".into());
                };
                let tree = (**tree).clone();
                let response = self.dispatch(host, crate::HostRequest::Emit { tree })?;
                self.response_value(response)
            }
            (VmValue::Component { handle, .. }, Some(host)) => {
                self.dispatch(host, crate::HostRequest::Attach { parent: None, child: handle })?;
                Ok(value)
            }
            _ => Ok(value),
        }
    }

    /// The upvalue for absolute register `index`, shared by every closure
    /// that captures that register while its frame runs.
    fn open_upvalue(&mut self, index: usize) -> Handle {
        if let Some((_, handle)) = self.open_upvalues.iter().find(|(at, _)| *at == index) {
            return *handle;
        }
        let handle = self.heap.alloc(HeapObject::Upvalue(Upvalue::Open(index)));
        self.open_upvalues.push((index, handle));
        handle
    }

    /// Close every open upvalue at or above absolute register `from`: the
    /// value moves into the upvalue, and closures keep sharing it.
    fn close_upvalues(&mut self, from: usize) {
        let mut index = 0;
        while index < self.open_upvalues.len() {
            let (at, handle) = self.open_upvalues[index];
            if at >= from {
                let value = self.registers[at];
                self.heap.barrier(value);
                if let Some(HeapObject::Upvalue(upvalue)) = self.heap.get_mut(handle) {
                    *upvalue = Upvalue::Closed(value);
                }
                self.open_upvalues.swap_remove(index);
            } else {
                index += 1;
            }
        }
    }
}

fn parse(source: &str) -> Result<crate::ast::BlockStatement, String> {
    let tokens = MeowMeowTokenizer::new(source)
        .tokenize()
        .map_err(|error| crate::evaluator::located(source, error.span.start, &error.message))?;
    // Any uppercase name is a component, as in the standard runtime.
    MeowMeowParser::with_open_component_names_namespaces_and_static_apis(
        tokens,
        Vec::<String>::new(),
        Vec::<String>::new(),
        Vec::<String>::new(),
    )
    .parse_program_block()
    .map_err(|error| crate::evaluator::located(source, error.span.start, &error.message))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(source: &str) -> Option<Value> {
        Vm::new().eval(source).unwrap_or_else(|error| panic!("{error}\n--- source ---\n{source}"))
    }

    #[test]
    fn arithmetic_locals_and_control_flow() {
        assert_eq!(eval("let a = 2\nlet b = a * 3 + 1\nb"), Some(Value::Number(7.0)));
        assert_eq!(eval("let n = 0\nlet i = 0\nwhile i < 5 { n = n + i\n i = i + 1 }\nn"), Some(Value::Number(10.0)));
        assert_eq!(eval("let x = 3\nif x > 2 { x = 1 } else { x = 0 }\nx"), Some(Value::Number(1.0)));
        assert_eq!(eval("\"a\" + 1"), Some(Value::String("a1".into())));
        assert_eq!(eval("1 > 2 || 3"), Some(Value::Number(3.0)));
    }

    #[test]
    fn functions_recursion_and_closures() {
        assert_eq!(eval("fn fact(n) { if n <= 1 { return 1 }\n return n * fact(n - 1) }\nfact(10)"), Some(Value::Number(3628800.0)));
        assert_eq!(
            eval("fn counter() { let n = 0\n return fn() { n = n + 1\n return n } }\nlet c = counter()\nc()\nc()"),
            Some(Value::Number(2.0))
        );
    }

    #[test]
    fn loops_break_continue_and_per_iteration_captures() {
        let source = "let fs = []\nfor i in [1, 2, 3, 4] {\n if i == 2 { continue }\n if i == 4 { break }\n fs.push(fn() { return i * 10 })\n}\nlet out = []\nfor f in fs { out.push(f()) }\nout";
        assert_eq!(
            eval(source),
            Some(Value::Array(vec![Value::Number(10.0), Value::Number(30.0)]))
        );
    }

    #[test]
    fn tables_arrays_and_math() {
        assert_eq!(eval("let t = { a = [1, 2] }\nt.a[1] = 5\nt.a[1] + len(t.a)"), Some(Value::Number(7.0)));
        assert_eq!(eval("Math.floor(Math.pi)"), Some(Value::Number(3.0)));
        assert_eq!(eval("[1, [2]] == [1, [2]]"), Some(Value::Bool(true)));
    }

    #[test]
    fn module_slots_persist_across_evaluations() {
        let mut vm = Vm::new();
        vm.eval("let level = 1\nfn current() { return level }").unwrap();
        vm.eval("level = 4").unwrap();
        assert_eq!(vm.eval("current()").unwrap(), Some(Value::Number(4.0)));
    }

    #[test]
    fn errors_name_the_line() {
        let error = Vm::new().eval("let a = 1\nassert(a == 2, \"a is two\")").unwrap_err();
        assert_eq!(error, "line 2: assert failed: a is two");
    }

    #[test]
    fn without_a_session_a_component_expression_is_a_tree() {
        assert_eq!(eval("let x = 1\nif false { T { } }\nx"), Some(Value::Number(1.0)));
        let Some(Value::ComponentExpr(tree)) = eval("T { T { } \"label\" }") else {
            panic!("expected a component tree");
        };
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.positionals, [Value::String("label".into())]);
    }
}

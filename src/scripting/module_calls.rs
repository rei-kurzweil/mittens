//! Calls an exported function of an MMS module file through the crate
//! evaluator: list a module's exported functions, materialize the component
//! tree one returns, or spawn it into a live world. These replace the legacy
//! runner's module helpers (docs/task/legacy-world-evaluator-removal.md).
//!
//! Like those helpers, a call keeps no session: `on(...)` handlers the module
//! registers are dropped, and engine code drives the spawned UI.
use crate::engine::ecs::{ComponentId, SignalEmitter, World};
use crate::engine::graphics::RenderAssets;
use crate::scripting::host::MittensHost;
use crate::scripting::object::{MaterializedCE, Value};
use crate::scripting::runtime_config::MittensRuntime;
use meow_meow_script as mms;
use std::path::Path;
use std::rc::Rc;

/// An exported function of a module, as `export fn name(params)`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModuleFunction {
    pub name: String,
    pub params: Vec<String>,
}

thread_local! {
    static RUNTIME: std::cell::RefCell<Option<Rc<MittensRuntime>>> =
        const { std::cell::RefCell::new(None) };
}

/// The Mittens runtime, built once per thread.
fn runtime() -> Result<Rc<MittensRuntime>, String> {
    RUNTIME.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(runtime) = slot.as_ref() {
            return Ok(Rc::clone(runtime));
        }
        let built = Rc::new(
            crate::scripting::runtime_config::build_mittens_runtime()
                .map_err(|error| format!("Mittens RuntimeSpec build failed: {error}"))?,
        );
        *slot = Some(Rc::clone(&built));
        Ok(built)
    })
}

/// The module's exported functions in source order, by parsing it (nothing
/// is evaluated).
pub(crate) fn module_functions(path: &Path) -> Result<Vec<ModuleFunction>, String> {
    let source = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read module '{}': {error}", path.display()))?;
    let program = runtime()?
        .runtime()
        .parse_program(&source)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(program
        .iter()
        .filter_map(|statement| match statement {
            mms::Statement::Assignment(assignment) if assignment.exported => {
                match &assignment.value {
                    mms::Expression::Function { params, .. } => Some(ModuleFunction {
                        name: assignment.name.0.clone(),
                        params: params.iter().map(|param| param.0.clone()).collect(),
                    }),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect())
}

/// The component tree `export(args)` returns, built without a live world.
pub(crate) fn materialize_module_export(
    path: &str,
    export: &str,
    args: &[Value],
) -> Result<MaterializedCE, String> {
    let (source, source_id) = call_source(path, export, args, false)?;
    let mut roots = materialize_source(&source, source_id)?;
    if roots.len() != 1 {
        return Err(format!(
            "{path}: {export}() must return one component, got {}",
            roots.len()
        ));
    }
    Ok(roots.remove(0))
}

/// The root component trees a module file emits, built without a live world.
pub(crate) fn materialize_module_roots(
    source: &str,
    path: &str,
) -> Result<Vec<MaterializedCE>, String> {
    let source_id = crate::scripting::runner::source_identity(path)?;
    materialize_source(source, source_id)
}

fn materialize_source(
    source: &str,
    source_id: mms::SourceId,
) -> Result<Vec<MaterializedCE>, String> {
    let configured = runtime()?;
    let mut session = configured.runtime().session(DropSignalHandlers(mms::StandardHost::new()));
    session
        .eval_with_source_id(source, Some(source_id))
        .map_err(|error| error.to_string())?;
    session
        .host()
        .0
        .resolved_roots()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|root| {
            crate::scripting::host::external_tree_to_legacy(root.tree)
                .map_err(|error| error.to_string())
        })
        .collect()
}

/// A [`mms::StandardHost`] that accepts and drops `on(...)` registrations, as
/// [`spawn_module_export`] does, so factories that wire handlers (panels)
/// still materialize.
struct DropSignalHandlers(mms::StandardHost);

impl mms::Host for DropSignalHandlers {
    fn dispatch_with_context(
        &mut self,
        context: &mut mms::HostContext,
        request: mms::HostRequest,
    ) -> Result<mms::HostResponse, mms::HostError> {
        match request {
            mms::HostRequest::RegisterSignalHandler { .. }
            | mms::HostRequest::RegisterSignalHandlerByName { .. }
            | mms::HostRequest::SetEventBindingBypass { .. }
            | mms::HostRequest::RemoveEventBinding { .. } => Ok(mms::HostResponse::Unit),
            request => self.0.dispatch_with_context(context, request),
        }
    }
}

/// Spawn what `export(args)` returns into `world` and return its root.
/// `initialize: false` leaves the tree uninitialized for the caller to attach
/// and initialize, as the legacy `_uninitialized` helpers did.
pub(crate) fn spawn_module_export(
    path: &str,
    export: &str,
    args: &[Value],
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    render_assets: Option<&mut RenderAssets>,
    initialize: bool,
) -> Result<ComponentId, String> {
    let (source, source_id) = call_source(path, export, args, !initialize)?;
    let configured = runtime()?;
    let mut intents = Vec::new();
    let mut routes = Vec::new();
    let value = {
        let mut host = MittensHost::new(world, emit, &mut intents)
            .with_bindings(configured.bindings())
            .with_signal_routes(&mut routes);
        if let Some(render_assets) = render_assets {
            host = host.with_render_assets(render_assets);
        }
        let mut session = configured.runtime().session(host);
        session
            .eval_with_source_id(&source, Some(source_id))
            .map_err(|error| format!("{path}: {export}(): {error}"))?
            .value
    };
    for intent in intents {
        emit.push_intent_now(ComponentId::default(), intent);
    }
    match value {
        Some(mms::Value::ComponentObject { id, .. }) => Ok(MittensHost::component_id(id)),
        other => Err(format!("{path}: {export}() returned {other:?}, not a component")),
    }
}

/// `import { export } from "file"` and the call, evaluated as a source beside
/// the module so the import (and the module's own imports) resolve. With
/// `keep`, the result is bound and returned instead of attached, so it stays
/// uninitialized.
fn call_source(
    path: &str,
    export: &str,
    args: &[Value],
    keep: bool,
) -> Result<(String, mms::SourceId), String> {
    let is_identifier = export.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && export.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !is_identifier {
        return Err(format!("'{export}' is not an exported function name"));
    }
    let module = Path::new(path);
    let file = module
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("module path '{path}' has no file name"))?;
    let caller = module.with_file_name("__module_call__.mms");
    let source_id = crate::scripting::runner::source_identity(&caller.to_string_lossy())?;
    let args = args.iter().map(literal).collect::<Result<Vec<_>, _>>()?.join(", ");
    let mut source = format!("import {{ {export} }} from {}\n", quoted(file));
    if keep {
        source += &format!("let module_call_result = {export}({args})\nreturn module_call_result\n");
    } else {
        source += &format!("{export}({args})\n");
    }
    Ok((source, source_id))
}

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// An argument as MMS source.
fn literal(value: &Value) -> Result<String, String> {
    Ok(match value {
        Value::Null => "null".into(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) if value.is_finite() => format!("{value:?}"),
        Value::String(text) => quoted(text),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(literal).collect::<Result<Vec<_>, _>>()?.join(", ")
        ),
        Value::Map(fields) => {
            let mut fields: Vec<_> = fields.iter().collect();
            fields.sort_by(|a, b| a.0.cmp(b.0));
            let fields = fields
                .into_iter()
                .map(|(name, value)| Ok(format!("{name} = {}", literal(value)?)))
                .collect::<Result<Vec<_>, String>>()?;
            format!("{{ {} }}", fields.join(" "))
        }
        other => return Err(format!("cannot pass {other:?} to an MMS module call")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn arguments_become_mms_literals() {
        let table = Value::Map(HashMap::from([
            ("b".to_string(), Value::Bool(true)),
            ("a".to_string(), Value::String("say \"hi\"".into())),
        ]));
        let args = [Value::Number(0.5), Value::Array(vec![Value::Null, table])];
        let literals: Vec<_> = args.iter().map(|arg| literal(arg).unwrap()).collect();
        assert_eq!(literals, ["0.5", "[null, { a = \"say \\\"hi\\\"\" b = true }]"]);
    }

    #[test]
    fn exports_are_listed_by_parsing_and_panels_materialize_and_spawn() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/components/primitives.mms");
        let names: Vec<_> = module_functions(Path::new(path))
            .unwrap()
            .into_iter()
            .map(|function| function.name)
            .collect();
        assert!(names.contains(&"cube".to_string()), "{names:?}");

        let tree = materialize_module_export(path, "cube", &[]).unwrap();
        assert!(!tree.component_type.is_empty());

        let mut world = World::default();
        let mut queue = crate::engine::ecs::CommandQueue::new();
        let root = spawn_module_export(path, "cube", &[], &mut world, &mut queue, None, false).unwrap();
        assert!(world.get_component_record(root).is_some());
        assert!(!world.is_initialized(root));
        let root = spawn_module_export(path, "cube", &[], &mut world, &mut queue, None, true).unwrap();
        assert!(world.is_initialized(root));
    }
}

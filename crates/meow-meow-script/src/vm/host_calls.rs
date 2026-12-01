//! The VM's host features (meowbyte slice F1): component methods and
//! fields, `query`/`query_all`/`->`, `on`/`on_global` and event bindings,
//! and namespace APIs. Each follows the tree walker's code path
//! (`evaluator.rs`, `evaluator_signals.rs`) so both evaluators send the host
//! the same requests.
use std::collections::HashMap;

use super::convert::{from_host, to_host};
use super::machine::{Frame, Vm};
use super::value::VmValue;
use crate::evaluator::{adopt_component_response, transport_to_value, unknown, validate_args};
use crate::host::{
    CallbackHandle, ComponentHandle, Host, HostContext, HostError, HostErrorKind, HostRequest,
    HostResponse, TransportValue,
};
use crate::object::Value;
use crate::runtime::{Catalog, SignalDeclaration, api_key};

/// What the VM needs from a session to reach its host.
pub(crate) struct HostLink<'a> {
    pub host: &'a mut dyn Host,
    pub context: &'a mut HostContext,
    pub catalog: &'a Catalog,
}

pub(crate) fn require<'l, 'a>(link: &'l mut Option<HostLink<'a>>, what: &str) -> Result<&'l mut HostLink<'a>, String> {
    link.as_mut().ok_or_else(|| format!("{what} needs a host session"))
}

fn host_error(error: HostError) -> String {
    crate::EvalError::Host(error).to_string()
}

impl Vm {
    pub(super) fn dispatch(&mut self, link: &mut HostLink<'_>, request: HostRequest) -> Result<HostResponse, String> {
        let response = link.host.dispatch_with_context(link.context, request).map_err(host_error)?;
        adopt_component_response(link.context, &response);
        Ok(match response {
            HostResponse::Value(value) => HostResponse::Value(value.adopted()),
            other => other,
        })
    }

    /// A host response as a VM value.
    pub(super) fn response_value(&mut self, response: HostResponse) -> Result<VmValue, String> {
        let value = match response {
            HostResponse::Value(value) => value,
            HostResponse::Transport(value) => transport_to_value(value).map_err(|error| error.to_string())?,
            HostResponse::Unit => Value::Null,
            HostResponse::Component { handle, component_type } => Value::ComponentObject { id: handle, component_type },
            HostResponse::Components(values) => Value::Array(
                values
                    .into_iter()
                    .map(|(id, component_type)| Value::ComponentObject { id, component_type })
                    .collect(),
            ),
            HostResponse::Source(_) => return Err("host returned source data where a value was expected".into()),
        };
        Ok(from_host(&mut self.heap, value))
    }

    pub(super) fn plain_args(&self, args: &[VmValue]) -> Result<Vec<Value>, String> {
        args.iter().map(|value| to_host(&self.heap, *value)).collect()
    }

    pub(super) fn host_query(
        &mut self,
        link: &mut HostLink<'_>,
        scope: Option<ComponentHandle>,
        selector: String,
        multiple: bool,
    ) -> Result<VmValue, String> {
        let response = self.dispatch(link, HostRequest::Query { selector, scope, multiple })?;
        let value = crate::evaluator::response_to_query_value(response).map_err(|error| error.to_string())?;
        Ok(from_host(&mut self.heap, value))
    }

    /// The query scope for `on`'s first argument or a `->` receiver.
    pub(super) fn scope_of(&self, value: VmValue) -> Option<Option<ComponentHandle>> {
        match value {
            VmValue::Component { handle, .. } => Some(Some(handle)),
            VmValue::Builtin(super::resolve::Builtin::World) => Some(None),
            VmValue::Symbol(name) if matches!(self.heap.string(name), Some("world" | "__mms_world__")) => Some(None),
            _ => None,
        }
    }

    /// `on(scope, signal, [name,] callback)` / `on_global(signal, [name,] callback)`.
    pub(super) fn register_signal(&mut self, link: &mut HostLink<'_>, args: &[VmValue], global: bool) -> Result<VmValue, String> {
        let which = if global { "on_global" } else { "on" };
        let (scope, signal_index) = if global {
            (None, 0)
        } else {
            let scope = args
                .first()
                .and_then(|value| self.scope_of(*value))
                .ok_or("on expects a live component or world as argument 0")?;
            (scope, 1)
        };
        let signal = match args.get(signal_index) {
            Some(VmValue::Str(handle)) => self.heap.string(*handle).unwrap_or_default().to_string(),
            _ => return Err(format!("{which} expects a signal name string as argument {signal_index}")),
        };
        let (name, function) = match &args[(signal_index + 1).min(args.len())..] {
            [function @ VmValue::Function(_)] => (None, *function),
            [VmValue::Str(name), function @ VmValue::Function(_)] => {
                (Some(self.heap.string(*name).unwrap_or_default().to_string()), *function)
            }
            _ => return Err(format!("{which} expects a callback, optionally preceded by a handler name")),
        };
        let operation_id = link
            .catalog
            .signals
            .get(&signal.to_lowercase())
            .map(SignalDeclaration::operation_id);
        if operation_id.is_none() && !link.catalog.signals.is_empty() {
            return Err(unknown("signal", &signal, link.catalog.signals.values().map(SignalDeclaration::name)).to_string());
        }
        let callback = link.context.allocate_callback();
        self.callbacks.insert(callback, function);
        let request = match operation_id {
            Some(operation_id) => HostRequest::RegisterSignalHandler { operation_id, scope, name, callback },
            None => HostRequest::RegisterSignalHandlerByName { scope, signal, name, callback },
        };
        match self.dispatch(link, request) {
            Ok(HostResponse::Unit) => {
                link.context
                    .event_bindings
                    .insert(callback, crate::host::EventBindingState { bypassed: false });
                Ok(from_host(&mut self.heap, Value::EventBinding(callback)))
            }
            Ok(other) => {
                self.callbacks.remove(&callback);
                Err(format!("signal registration returned unexpected response {other:?}"))
            }
            Err(error) => {
                self.callbacks.remove(&callback);
                Err(error)
            }
        }
    }

    /// `binding.remove()` / `binding.bypass(bool)`.
    pub(super) fn event_binding_method(
        &mut self,
        link: &mut HostLink<'_>,
        callback: CallbackHandle,
        method: &str,
        args: &[VmValue],
    ) -> Result<VmValue, String> {
        if !link.context.owns_callback(callback) {
            return Err(host_error(HostError {
                kind: HostErrorKind::ForeignHandle,
                operation: method.into(),
                message: "event binding belongs to another session".into(),
            }));
        }
        let retained = link.context.event_bindings.get(&callback).copied();
        let request = match (method, args) {
            ("remove", []) => {
                if retained.is_none() {
                    return Ok(VmValue::Null);
                }
                HostRequest::RemoveEventBinding { callback }
            }
            ("bypass", [VmValue::Bool(bypassed)]) => {
                let state = retained.ok_or_else(|| {
                    host_error(HostError {
                        kind: HostErrorKind::StaleHandle,
                        operation: "bypass".into(),
                        message: "event binding has been removed".into(),
                    })
                })?;
                if state.bypassed == *bypassed {
                    return Ok(VmValue::Null);
                }
                HostRequest::SetEventBindingBypass { callback, bypassed: *bypassed }
            }
            ("remove", _) => return Err("binding.remove expects no arguments".into()),
            ("bypass", _) => return Err("binding.bypass expects one boolean".into()),
            _ => return Err(format!("unknown event binding method '{method}'")),
        };
        match self.dispatch(link, request)? {
            HostResponse::Unit => {}
            other => return Err(format!("event binding operation returned unexpected response {other:?}")),
        }
        if method == "remove" {
            link.context.event_bindings.remove(&callback);
            self.callbacks.remove(&callback);
        } else if let [VmValue::Bool(bypassed)] = args {
            if let Some(state) = link.context.event_bindings.get_mut(&callback) {
                state.bypassed = *bypassed;
            }
        }
        Ok(VmValue::Null)
    }

    /// The component's type if it is live and this session's; a dead
    /// component's script fields are dropped.
    pub(super) fn validate_receiver(&mut self, link: &mut HostLink<'_>, id: ComponentHandle) -> Result<String, String> {
        if !link.context.owns_component(id) {
            return Err(host_error(HostError {
                kind: HostErrorKind::ForeignHandle,
                operation: "component_field".into(),
                message: "component belongs to another session".into(),
            }));
        }
        let response = self.dispatch(link, HostRequest::ValidateComponents { components: vec![id] })?;
        let HostResponse::Components(live) = response else {
            return Err("validate_components must return live components".into());
        };
        if let Some((_, ty)) = live.into_iter().find(|(handle, _)| *handle == id) {
            return Ok(ty);
        }
        self.component_fields.remove(&id);
        Err(host_error(HostError {
            kind: HostErrorKind::StaleHandle,
            operation: "component_field".into(),
            message: "component no longer exists".into(),
        }))
    }

    pub(super) fn component_field(&mut self, link: &mut HostLink<'_>, id: ComponentHandle, key: &str) -> Result<VmValue, String> {
        self.validate_receiver(link, id)?;
        Ok(self
            .component_fields
            .get(&id)
            .and_then(|fields| fields.get(key))
            .copied()
            .unwrap_or(VmValue::Null))
    }

    pub(super) fn set_component_field(
        &mut self,
        link: &mut HostLink<'_>,
        id: ComponentHandle,
        key: Box<str>,
        value: VmValue,
    ) -> Result<(), String> {
        let ty = self.validate_receiver(link, id)?;
        let native = matches!(&*key, "query" | "query_all")
            || link.catalog.components.get(&ty.to_lowercase()).is_some_and(|spec| {
                spec.methods.keys().any(|name| name.eq_ignore_ascii_case(&key))
                    || spec.properties.keys().any(|name| name.eq_ignore_ascii_case(&key))
            });
        if native {
            return Err(format!("cannot replace native component member '{key}'"));
        }
        self.component_fields.entry(id).or_insert_with(HashMap::new).insert(key, value);
        Ok(())
    }

    /// `component.method(args)` with the receiver at `at`, the arguments at
    /// `args`; a script field holding a function is called like a closure.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn component_method(
        &mut self,
        frames: &mut Vec<Frame>,
        link: &mut HostLink<'_>,
        id: ComponentHandle,
        kind: u32,
        method: &str,
        at: usize,
        args: usize,
        argc: usize,
    ) -> Result<(), String> {
        if let Some(callback) = self.component_fields.get(&id).and_then(|fields| fields.get(method)).copied() {
            self.validate_receiver(link, id)?;
            return self.call(frames, &mut None, callback, args, argc, at);
        }
        let component_type = self.heap.component_type(kind).to_string();
        if matches!(method, "query" | "query_all") {
            let selector = match &self.registers[args..args + argc] {
                [VmValue::Str(selector)] => self.heap.string(*selector).unwrap_or_default().to_string(),
                [_] => return Err(format!("{method} expects a selector string")),
                _ => return Err(format!("{method} expects exactly one selector argument")),
            };
            let value = self.host_query(link, Some(id), selector, method == "query_all")?;
            self.registers[at] = value;
            return Ok(());
        }
        let Some(spec) = link.catalog.components.get(&component_type.to_lowercase()).cloned() else {
            return Err(unknown("component", &component_type, link.catalog.components.keys().map(String::as_str)).to_string());
        };
        let Some(signature) = spec.methods.get(method) else {
            // A stale receiver reports that before a missing method.
            self.validate_receiver(link, id)?;
            return Err(format!("component field or method '{method}' is missing"));
        };
        let mut values = self.plain_args(&self.registers[args..args + argc].to_vec())?;
        validate_args(&format!("{component_type}.{method}"), signature, &mut values).map_err(|error| error.to_string())?;
        let operation_id = link
            .catalog
            .component_operations
            .get(&component_type.to_lowercase())
            .and_then(|operations| operations.methods.get(&method.to_lowercase()).copied());
        let request = match operation_id {
            Some(operation_id) => HostRequest::InvokeComponentMethod { operation_id, component: id, args: values },
            None => HostRequest::InvokeComponentMethodByName {
                component: id,
                component_type,
                method: method.to_string(),
                args: values,
            },
        };
        let response = self.dispatch(link, request)?;
        self.registers[at] = self.response_value(response)?;
        Ok(())
    }

    /// A namespace or top-level host API: `Physics.raycast(...)`, `fetch(...)`.
    pub(super) fn call_api(
        &mut self,
        link: &mut HostLink<'_>,
        namespace: Option<&str>,
        name: &str,
        args: &[VmValue],
    ) -> Result<VmValue, String> {
        let key = api_key(namespace, name);
        let spec = link.catalog.apis.get(&key).cloned().ok_or_else(|| format!("unknown host API '{key}'"))?;
        let mut values = self.plain_args(args)?;
        validate_args(&spec.id, &spec.signature, &mut values).map_err(|error| error.to_string())?;
        let transport = values
            .into_iter()
            .map(|value| self.to_transport(link, value))
            .collect::<Result<Vec<_>, _>>()?;
        let request = match link.catalog.api_operation_ids.get(&key).copied() {
            Some(operation_id) => HostRequest::CallApiById { operation_id, args: transport },
            None => HostRequest::CallApi { api_id: spec.id.clone(), args: transport },
        };
        let response = self.dispatch(link, request)?;
        self.response_value(response)
    }

    fn to_transport(&mut self, link: &mut HostLink<'_>, value: Value) -> Result<TransportValue, String> {
        Ok(match value {
            Value::Null => TransportValue::Null,
            Value::Bool(value) => TransportValue::Bool(value),
            Value::Number(value) => TransportValue::Number(value),
            Value::TypeTag(tag) => TransportValue::TypeTag(tag),
            Value::RecordType(ty) => TransportValue::RecordType(ty),
            Value::String(value) | Value::Identifier(value) => TransportValue::String(value),
            Value::Array(items) => TransportValue::Array(
                items.into_iter().map(|item| self.to_transport(link, item)).collect::<Result<_, _>>()?,
            ),
            Value::Map(fields) => TransportValue::Table(
                fields
                    .into_iter()
                    .map(|(key, value)| Ok((key, self.to_transport(link, value)?)))
                    .collect::<Result<_, String>>()?,
            ),
            Value::ComponentObject { id, component_type } => TransportValue::TypedComponent { handle: id, component_type },
            other => return Err(format!("value {other:?} cannot cross the host boundary")),
        })
    }

    /// `Namespace.method(args)` and `name(args)` for host APIs, or an error
    /// naming what the symbol isn't.
    pub(super) fn symbol_call(
        &mut self,
        link: &mut Option<HostLink<'_>>,
        symbol: &str,
        method: Option<&str>,
        args: &[VmValue],
    ) -> Result<VmValue, String> {
        let link = require(link, &format!("'{symbol}'"))?;
        match method {
            Some(method) if link.catalog.has_namespace(symbol) => self.call_api(link, Some(symbol), method, args),
            Some(_) => Err(unknown("component or namespace", symbol, link.catalog.components.keys().map(String::as_str)).to_string()),
            None if link.catalog.apis.contains_key(&api_key(None, symbol)) => self.call_api(link, None, symbol, args),
            None => Err(format!("value is not callable: {symbol}")),
        }
    }
}

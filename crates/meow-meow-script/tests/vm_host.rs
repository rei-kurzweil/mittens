//! Host features on the meowbyte VM (slice F1): `on` handlers and event
//! bindings, callbacks the host invokes, host APIs. Every test runs on a
//! tree-walker session and on a VM session (`Session::use_vm`) and expects
//! the same host events and results.
use meow_meow_script::*;

fn runtime() -> ConfiguredRuntime<u8> {
    let mut builder = RuntimeSpec::builder::<u8>();
    builder
        .with_standard_builtins()
        .signal("FrameTick", Vec::new(), 1)
        .signal("Click", Vec::new(), 2);
    builder.namespace("test", |namespace| {
        namespace.api("echo", ValueSignature::new(vec![ValueType::Any], ValueType::Any), 3);
    });
    builder.build().unwrap()
}

/// Run `check` on a tree-walker session and on a VM session.
fn both(check: impl Fn(&mut Session<EventStreamHost>, &str)) {
    let configured = runtime();
    let mut walker = configured.runtime().session(EventStreamHost::new());
    check(&mut walker, "tree walker");
    let mut vm = configured.runtime().session(EventStreamHost::new());
    vm.use_vm();
    check(&mut vm, "vm");
}

fn invoke(session: &mut Session<EventStreamHost>, callback: CallbackHandle, arg: TransportValue) -> Value {
    session
        .invoke_callback_invocation(CallbackInvocation { callback, args: vec![arg] })
        .unwrap()
}

fn binding(value: Option<Value>, mode: &str) -> CallbackHandle {
    match value {
        Some(Value::EventBinding(handle)) => handle,
        other => panic!("{mode}: expected an event binding, got {other:?}"),
    }
}

#[test]
fn world_handlers_register_and_return_their_result() {
    both(|session, mode| {
        let value = session
            .eval("on(world, \"FrameTick\", fn(event) { return event })")
            .unwrap_or_else(|error| panic!("{mode}: {error}"))
            .value;
        let handle = binding(value, mode);
        assert!(
            matches!(session.host().events.last(), Some(HostEvent::SignalById { scope: None, callback, .. }) if *callback == handle),
            "{mode}: {:?}",
            session.host().events
        );
        assert_eq!(invoke(session, handle, TransportValue::Number(1.0)), Value::Number(1.0), "{mode}");
    });
}

#[test]
fn handlers_share_state_with_later_evaluations() {
    both(|session, mode| {
        let handle = binding(
            session
                .eval("let ticks = 0\nlet binding = on(world, \"FrameTick\", fn(event) { ticks = ticks + event })\nbinding")
                .unwrap_or_else(|error| panic!("{mode}: {error}"))
                .value,
            mode,
        );
        invoke(session, handle, TransportValue::Number(2.0));
        invoke(session, handle, TransportValue::Number(3.0));
        assert_eq!(session.eval("ticks").unwrap().value, Some(Value::Number(5.0)), "{mode}");
    });
}

#[test]
fn event_payload_tables_reach_the_handler() {
    both(|session, mode| {
        let handle = binding(
            session
                .eval("on(world, \"Click\", fn(event) { return event.x * 10 })")
                .unwrap_or_else(|error| panic!("{mode}: {error}"))
                .value,
            mode,
        );
        let payload = TransportValue::Table(vec![("x".into(), TransportValue::Number(4.0))]);
        assert_eq!(invoke(session, handle, payload), Value::Number(40.0), "{mode}");
    });
}

#[test]
fn bypass_skips_delivery_and_remove_is_permanent() {
    both(|session, mode| {
        let handle = binding(
            session
                .eval("let binding = on(world, \"FrameTick\", fn(event) { return 7 })\nbinding")
                .unwrap_or_else(|error| panic!("{mode}: {error}"))
                .value,
            mode,
        );
        session.eval("binding.bypass(true)").unwrap();
        assert_eq!(invoke(session, handle, TransportValue::Null), Value::Null, "{mode}: bypassed");
        session.eval("binding.bypass(false)").unwrap();
        assert_eq!(invoke(session, handle, TransportValue::Null), Value::Number(7.0), "{mode}: resumed");
        session.eval("binding.remove()").unwrap();
        assert!(
            matches!(session.host().events.last(), Some(HostEvent::BindingRemove { callback }) if *callback == handle),
            "{mode}"
        );
        let events = session.host().events.len();
        session.eval("binding.remove()").unwrap();
        assert_eq!(session.host().events.len(), events, "{mode}: a second remove sends nothing");
        assert_eq!(invoke(session, handle, TransportValue::Null), Value::Null, "{mode}: removed");
    });
}

#[test]
fn namespace_apis_send_validated_transport_arguments() {
    both(|session, mode| {
        session
            .eval("test.echo({ a = [1, 2] })")
            .unwrap_or_else(|error| panic!("{mode}: {error}"));
        let Some(HostEvent::ApiById { args, .. }) = session.host().events.last() else {
            panic!("{mode}: {:?}", session.host().events);
        };
        assert_eq!(
            args,
            &[TransportValue::Table(vec![(
                "a".into(),
                TransportValue::Array(vec![TransportValue::Number(1.0), TransportValue::Number(2.0)])
            )])],
            "{mode}"
        );
        assert!(session.eval("test.echo()").is_err(), "{mode}: arity is checked");
    });
}

#[test]
fn unknown_signals_are_errors() {
    both(|session, mode| {
        let error = session.eval("on(world, \"Tick\", fn(event) {})").unwrap_err().to_string();
        assert!(error.contains("Tick"), "{mode}: {error}");
    });
}

/// `EventStreamHost` plus in-memory module sources for imports.
struct ModuleHost {
    events: EventStreamHost,
    sources: std::collections::HashMap<&'static str, &'static str>,
}

impl Host for ModuleHost {
    fn dispatch_with_context(&mut self, context: &mut HostContext, request: HostRequest) -> Result<HostResponse, HostError> {
        match request {
            HostRequest::LoadSource { specifier, .. } => {
                let source = self.sources.get(specifier.as_str()).ok_or_else(|| HostError {
                    kind: HostErrorKind::SourceFailure,
                    operation: "load_source".into(),
                    message: format!("no module {specifier}"),
                })?;
                Ok(HostResponse::Source(LoadedSource {
                    identity: SourceId::new(specifier),
                    source: (*source).to_string(),
                }))
            }
            other => self.events.dispatch_with_context(context, other),
        }
    }
}

fn both_with_modules(check: impl Fn(&mut Session<ModuleHost>, &str)) {
    let configured = runtime();
    let host = || ModuleHost {
        events: EventStreamHost::new(),
        sources: std::collections::HashMap::from([(
            "math.mms",
            "test.echo(\"loaded\")\nexport fn double(x) { return x * 2 }\nexport let base = 10\nlet hidden = 1",
        )]),
    };
    let mut walker = configured.runtime().session(host());
    check(&mut walker, "tree walker");
    let mut vm = configured.runtime().session(host());
    vm.use_vm();
    check(&mut vm, "vm");
}

#[test]
fn imported_functions_and_values_work_and_a_module_runs_once() {
    both_with_modules(|session, mode| {
        let value = session
            .eval("import { double, base } from \"math.mms\"\ndouble(base)")
            .unwrap_or_else(|error| panic!("{mode}: {error}"))
            .value;
        assert_eq!(value, Some(Value::Number(20.0)), "{mode}");
        session
            .eval("import { double as twice } from \"math.mms\"\ntwice(1)")
            .unwrap_or_else(|error| panic!("{mode}: {error}"));
        let loads = session
            .host()
            .events
            .events
            .iter()
            .filter(|event| matches!(event, HostEvent::ApiById { .. }))
            .count();
        assert_eq!(loads, 1, "{mode}: the module's top level ran once");
    });
}

#[test]
fn only_exported_names_can_be_imported() {
    both_with_modules(|session, mode| {
        let error = session.eval("import { hidden } from \"math.mms\"").unwrap_err().to_string();
        assert!(error.contains("hidden"), "{mode}: {error}");
    });
}

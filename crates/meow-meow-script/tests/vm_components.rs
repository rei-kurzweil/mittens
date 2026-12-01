//! Component expressions on the meowbyte VM (slice G): the trees each
//! evaluator sends the host must match. Every test runs on a tree-walker
//! session and a VM session.
use meow_meow_script::*;

fn runtime() -> ConfiguredRuntime<u8> {
    let mut builder = RuntimeSpec::builder::<u8>();
    builder
        .with_standard_builtins()
        .host_component("T", 0, |component| {
            component
                .builder_call("scale", ValueSignature::new(vec![ValueType::Number], ValueType::Null))
                .property("label", ValueType::String)
                .positional(ValueType::String);
        })
        .host_component("Data", 1, |component| {
            component.body_mode(ComponentBodyMode::PropsOnly);
        });
    builder.build().unwrap()
}

fn both(check: impl Fn(&mut Session<EventStreamHost>, &str)) {
    let configured = runtime();
    let mut walker = configured.runtime().session(EventStreamHost::new());
    check(&mut walker, "tree walker");
    let mut vm = configured.runtime().session(EventStreamHost::new());
    vm.use_vm();
    check(&mut vm, "vm");
}

fn eval(session: &mut Session<EventStreamHost>, mode: &str, source: &str) -> Option<Value> {
    session.eval(source).unwrap_or_else(|error| panic!("{mode}: {error}")).value
}

fn last_emitted(session: &Session<EventStreamHost>, mode: &str) -> MaterializedCE {
    session
        .host()
        .events
        .iter()
        .rev()
        .find_map(|event| match event {
            HostEvent::Emit { tree, .. } => Some(tree.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{mode}: nothing emitted: {:?}", session.host().events))
}

fn kinds(session: &Session<EventStreamHost>) -> Vec<&'static str> {
    session
        .host()
        .events
        .iter()
        .map(|event| match event {
            HostEvent::Emit { .. } => "emit",
            HostEvent::Register { .. } => "register",
            HostEvent::Attach { .. } => "attach",
            _ => "other",
        })
        .collect()
}

#[test]
fn a_top_level_component_is_emitted_with_its_body() {
    both(|session, mode| {
        let value = eval(session, mode, "T { scale(2)\n label = \"a\"\n T { }\n \"pos\" }");
        assert!(matches!(value, Some(Value::ComponentObject { .. })), "{mode}: {value:?}");
        let tree = last_emitted(session, mode);
        assert_eq!(tree.component_type, "T", "{mode}");
        assert_eq!(tree.initializer_calls.len(), 1, "{mode}");
        assert_eq!(tree.initializer_calls[0].name, "scale", "{mode}");
        assert_eq!(tree.initializer_calls[0].arguments, [Value::Number(2.0)], "{mode}");
        assert!(tree.initializer_calls[0].operation_id.is_some(), "{mode}: bound builder call");
        assert_eq!(tree.properties.len(), 1, "{mode}");
        assert_eq!(tree.properties[0].value, Value::String("a".into()), "{mode}");
        assert_eq!(tree.positionals, [Value::String("pos".into())], "{mode}");
        assert_eq!(tree.children.len(), 1, "{mode}");
        assert!(tree.constructor.operation_id.is_some(), "{mode}: default constructor");
    });
}

#[test]
fn a_let_bound_component_registers_and_attaches_as_a_child() {
    both(|session, mode| {
        eval(session, mode, "let child = T { label = \"c\" }\nT { child }");
        assert_eq!(kinds(session), ["register", "emit"], "{mode}");
        let HostEvent::Register { handle, .. } = &session.host().events[0] else { unreachable!() };
        let tree = last_emitted(session, mode);
        assert!(
            matches!(tree.children.as_slice(), [CeChild::Attach(attached)] if attached == handle),
            "{mode}: {:?}",
            tree.children
        );
    });
}

#[test]
fn a_returned_component_is_registered_and_a_statement_attaches_it() {
    both(|session, mode| {
        eval(session, mode, "fn make() { return T { label = \"f\" } }\nlet kept = make()\nmake()");
        assert_eq!(kinds(session), ["register", "register", "attach"], "{mode}");
    });
}

#[test]
fn props_only_bodies_capture_every_assignment() {
    both(|session, mode| {
        eval(session, mode, "let x = 1\nData { x = 5\n extra = \"y\" }");
        let tree = last_emitted(session, mode);
        let names: Vec<_> = tree.properties.iter().map(|property| property.name.as_str()).collect();
        assert_eq!(names, ["x", "extra"], "{mode}");
        assert_eq!(session.eval("x").unwrap().value, Some(Value::Number(1.0)), "{mode}: x unchanged");
    });
}

#[test]
fn loops_and_conditions_in_a_body_add_children() {
    both(|session, mode| {
        eval(
            session,
            mode,
            "T {\n for i in [1, 2, 3] {\n if i != 2 { T { label = \"c\" + i } }\n }\n}",
        );
        let tree = last_emitted(session, mode);
        assert_eq!(tree.children.len(), 2, "{mode}");
        let CeChild::Spawn(first) = &tree.children[0] else { panic!("{mode}") };
        assert_eq!(first.properties[0].value, Value::String("c1".into()), "{mode}");
    });
}

#[test]
fn unknown_builder_calls_are_errors() {
    both(|session, mode| {
        let error = session.eval("T { missing(1) }").unwrap_err().to_string();
        assert!(error.contains("missing"), "{mode}: {error}");
    });
}

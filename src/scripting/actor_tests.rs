use crate::engine::ecs::component::{ActorComponent, ActorKind, ActorRole, AgentBrain};
use crate::engine::ecs::{CommandQueue, EventSignal, RxWorld, World};
use crate::scripting::host::MittensHost;
use crate::scripting::{runner::RuntimeSpecSession, unparser::unparse_component};
use meow_meow_script as mms;

fn eval(session: &mut mms::Session<MittensHost<'_, '_>>, source: &str) -> mms::Value {
    session.eval(source).unwrap().value.unwrap_or(mms::Value::Null)
}

fn text(value: mms::Value) -> String {
    match value {
        mms::Value::String(text) => text,
        other => format!("{other:?}"),
    }
}

#[test]
fn players_agents_and_replicas_are_actors_with_their_own_kind_and_role() {
    let configured = crate::scripting::runtime_config::build_mittens_runtime().unwrap();
    let mut world = World::default();
    let mut queue = CommandQueue::new();
    let mut intents = Vec::new();
    let host =
        MittensHost::new(&mut world, &mut queue, &mut intents).with_bindings(configured.bindings());
    let mut session = configured.runtime().session(host);
    eval(
        &mut session,
        r#"
        let roster = T { name = "roster"
            Player.local().label("Player").avatar("miku") { name = "me" }
            Agent.script().label("CPU 1").avatar("mitten").order(1) { name = "cpu1" }
            Actor.replica(7).represents("player").label("dan") { name = "dan" }
            Actor {}
        }
        roster
        let body = T { name = "body" }
        body
    "#,
    );
    assert_eq!(text(eval(&mut session, r#"len(roster.query_all("actor"))"#)), "Number(4.0)");
    for (name, kind, role) in [
        ("me", "player", "player"),
        ("cpu1", "agent", "agent"),
        ("dan", "replica", "player"),
    ] {
        let actor = format!("roster.query(\"#{name}\")");
        assert_eq!(text(eval(&mut session, &format!("{actor}.kind()"))), kind);
        assert_eq!(text(eval(&mut session, &format!("{actor}.represents()"))), role);
    }
    assert_eq!(text(eval(&mut session, r#"roster.query("#cpu1").avatar()"#)), "mitten");
    assert_eq!(text(eval(&mut session, r#"roster.query("#dan").peer()"#)), "Number(7.0)");
    assert_eq!(text(eval(&mut session, r#"roster.query("#me").peer()"#)), "Null");

    // The body is a plain reference, set and cleared by scripts.
    eval(&mut session, r#"roster.query("#cpu1").set_body(body)"#);
    assert!(matches!(
        eval(&mut session, r#"roster.query("#cpu1").body()"#),
        mms::Value::ComponentObject { .. }
    ));
    eval(&mut session, r#"roster.query("#cpu1").set_body(null)"#);
    assert_eq!(text(eval(&mut session, r#"roster.query("#cpu1").body()"#)), "Null");

    // One ActorChanged per real change, scoped to the actor.
    eval(&mut session, r#"roster.query("#cpu1").set_avatar("miku")"#);
    eval(&mut session, r#"roster.query("#cpu1").set_avatar("miku")"#);
    eval(&mut session, r#"roster.query("#me").set_label("Player")"#);
    assert!(session.eval(r#"Player.local().represents("agent") {}"#).is_err());
    drop(session);

    let cpu1 = world
        .all_components()
        .find(|&id| world.component_label(id) == Some("cpu1"))
        .unwrap();
    let actor = world.get_component_by_id_as::<ActorComponent>(cpu1).unwrap();
    assert_eq!(actor.kind, ActorKind::Agent(AgentBrain::Script));
    assert_eq!((actor.avatar.as_str(), actor.order), ("miku", 1));

    let mut rx = RxWorld::default();
    queue.drain_into_rx(&mut rx);
    let changed: Vec<_> = rx
        .drain_ready_events()
        .into_iter()
        .filter_map(|signal| match signal.event {
            Some(EventSignal::DataEvent { name, payload }) if name == "ActorChanged" => {
                Some((signal.scope, payload))
            }
            _ => None,
        })
        .collect();
    assert_eq!(changed, [(cpu1, Some(cpu1))]);
}

#[test]
fn actors_round_trip_through_mms() {
    let mut replica = ActorComponent::replica(3);
    replica.set_represents(ActorRole::Agent).unwrap();
    replica.label = "CPU 2".into();
    let mut player = ActorComponent::player();
    player.avatar = "lumae".into();
    player.order = 2;
    for actor in [
        player,
        ActorComponent::script_agent(),
        replica,
        ActorComponent::new(ActorKind::Actor),
    ] {
        let text = unparse_component(&crate::engine::ecs::component::Component::to_mms_ast(
            &actor,
            &World::default(),
        ));
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut queue = CommandQueue::new();
        RuntimeSpecSession::start_at_path(
            &text,
            "examples/actor-test.mms",
            &mut world,
            &mut rx,
            None,
            &mut queue,
        )
        .unwrap();
        let restored = world
            .all_components()
            .find_map(|id| world.get_component_by_id_as::<ActorComponent>(id))
            .unwrap_or_else(|| panic!("no actor from {text}"));
        assert_eq!(*restored, actor, "{text}");
    }
}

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
    assert_eq!(text(eval(&mut session, r##"roster.query("#cpu1").avatar()"##)), "mitten");
    assert_eq!(text(eval(&mut session, r##"roster.query("#dan").peer()"##)), "Number(7.0)");
    assert_eq!(text(eval(&mut session, r##"roster.query("#me").peer()"##)), "Null");

    // The body is a plain reference, set and cleared by scripts.
    eval(&mut session, r##"roster.query("#cpu1").set_body(body)"##);
    assert!(matches!(
        eval(&mut session, r##"roster.query("#cpu1").body()"##),
        mms::Value::ComponentObject { .. }
    ));
    eval(&mut session, r##"roster.query("#cpu1").set_body(null)"##);
    assert_eq!(text(eval(&mut session, r##"roster.query("#cpu1").body()"##)), "Null");

    // One ActorChanged per real change, scoped to the actor.
    eval(&mut session, r##"roster.query("#cpu1").set_avatar("miku")"##);
    eval(&mut session, r##"roster.query("#cpu1").set_avatar("miku")"##);
    eval(&mut session, r##"roster.query("#me").set_label("Player")"##);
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
            Some(EventSignal::ActorChanged { actor }) => Some((signal.scope, Some(actor))),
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

#[test]
fn avatar_panel_sets_the_chosen_actors_avatar_and_stacks_chips_under_cards() {
    use crate::engine::Universe;
    use crate::engine::ecs::component::TextComponent;
    use crate::engine::ecs::{ComponentId, SignalEmitter};
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { avatar_picker_panel } from "../assets/components/panels/avatar_picker_panel.mms"
            let roster = T { name = "roster"
                Player.local().label("Player").avatar("mitten") { name = "me" }
                Agent.script().label("CPU 1").avatar("mitten").order(11) { name = "cpu1" }
                Agent.script().label("CPU 2").avatar("miku").order(12) { name = "cpu2" }
                Actor.replica(4).represents("player").label("dan").avatar("miku").order(1) { name = "dan" }
            }
            roster
            let picker = avatar_picker_panel({
                root_name = "picker" status = "" show_actors = true
                choices = [{ id = "mitten" label = "Mitten" }, { id = "miku" label = "Miku" }]
                on_select = fn(choice) {}
            })
            picker.root
            "#,
            "examples/_actor_panel_test.mms",
        )
        .unwrap();
    let named = |scene: &Universe, name: &str| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(name))
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    let labels_below = |scene: &Universe, root: ComponentId| {
        let mut labels: Vec<String> = scene
            .world
            .find_all_components(root, "text")
            .into_iter()
            .filter_map(|id| scene.world.get_component_by_id_as::<TextComponent>(id))
            .map(|text| text.text.clone())
            .collect();
        labels.sort();
        labels
    };
    let click = |scene: &mut Universe, target: ComponentId| {
        scene.command_queue.push_event(
            target,
            EventSignal::Click {
                raycaster: target,
                renderable: target,
                hit_point: [0.0; 3],
                screen_pos_px: None,
            },
        );
        for _ in 0..2 {
            scene.update(1.0 / 60.0, &Default::default());
        }
    };
    scene.update(1.0 / 60.0, &Default::default());

    // People elsewhere choose for themselves: no chip for dan in the chooser.
    let chooser = named(&scene, "avatar_picker_actors");
    assert_eq!(labels_below(&scene, chooser), ["CPU 1", "CPU 2", "Player"]);
    let mitten = named(&scene, "avatar_picker_mitten_actors");
    let miku = named(&scene, "avatar_picker_miku_actors");
    assert_eq!(labels_below(&scene, mitten), ["CPU 1", "Player"]);
    assert_eq!(labels_below(&scene, miku), ["CPU 2", "dan"]);

    // The player is chosen first; pick CPU 1, then the Miku card.
    let cpu1_chip = scene
        .world
        .find_all_components(chooser, "text")
        .into_iter()
        .find(|&id| {
            scene.world.get_component_by_id_as::<TextComponent>(id).unwrap().text == "CPU 1"
        })
        .and_then(|text| {
            let mut node = text;
            while let Some(parent) = scene.world.parent_of(node) {
                if scene.world.parent_of(parent) == Some(chooser) {
                    return Some(parent);
                }
                node = parent;
            }
            None
        })
        .unwrap();
    click(&mut scene, cpu1_chip);
    let miku_card = named(&scene, "avatar_picker_miku");
    click(&mut scene, miku_card);
    let cpu1 = named(&scene, "cpu1");
    assert_eq!(
        scene.world.get_component_by_id_as::<ActorComponent>(cpu1).unwrap().avatar,
        "miku"
    );
    let me = named(&scene, "me");
    assert_eq!(
        scene.world.get_component_by_id_as::<ActorComponent>(me).unwrap().avatar,
        "mitten"
    );
    assert_eq!(labels_below(&scene, named(&scene, "avatar_picker_miku_actors")), ["CPU 1", "CPU 2", "dan"]);
    assert_eq!(labels_below(&scene, named(&scene, "avatar_picker_mitten_actors")), ["Player"]);
}

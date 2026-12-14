//! The native Room / RoomGraph components from MMS: links with parts,
//! set_current, hiding unloaded rooms, signals and adopt.

use super::rocket_motion_tests::{TestClock, advance};
use crate::engine::Universe;
use crate::engine::ecs::component::TextComponent;
use crate::engine::ecs::{EventSignal, SignalEmitter, World};

fn named(world: &World, label: &str) -> crate::engine::ecs::ComponentId {
    world
        .all_components()
        .find(|&id| world.component_label(id) == Some(label))
        .unwrap_or_else(|| panic!("missing {label}"))
}

fn log(world: &World) -> String {
    world
        .get_component_by_id_as::<TextComponent>(named(world, "room_log"))
        .unwrap()
        .text
        .clone()
}

#[test]
fn rooms_load_by_links_from_the_current_room() {
    let mut scene = Universe::new(World::default());
    let clock = std::sync::Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    // Rooms far from the origin, so no default camera stands in a region.
    scene
        .load_mms_source_at_path(
            r#"
            let zones = T.position(500.0, 0.0, 500.0) {}
            zones
            fn zone(x) {
                let one = Zone.cube([1.0, 1.0, 1.0]) {}
                let spot = T.position(x, 0.0, 0.0) { one }
                zones.attach(spot)
                return one
            }
            let a = Room.region(zone(0.0)) { name = "room_a" T { name = "a_prop" } }
            let b = Room.region([zone(10.0), zone(12.0)]) { name = "room_b" T { name = "b_prop" } }
            let c = Room.label("Outside") { name = "room_c" T { name = "c_prop" } }
            let elsewhere = T.position(3.0, 0.0, 0.0) { name = "elsewhere" }
            let far_view = T { name = "far_view" }
            elsewhere.attach(far_view)
            c.adopt(far_view)
            let door = T { name = "door" }
            let graph = RoomGraph.load_distance(1) { name = "graph" }
            graph.link(a, b, door)
            graph.link(b, c)
            graph.set_current(a)
            let text = Text { name = "room_log" "" }
            text
            let state = { log = "" }
            fn note(line) {
                state.log = state.log + line
                text.set_text(state.log)
            }
            on(graph, "RoomChanged", fn(event) { note("changed;") })
            on(c, "RoomLoaded", fn(event) { note("c " + event.loaded + ";") })
            let events = T { name = "room_events" }
            events
            on(events, "DataEvent", fn(event) {
                if event == "to_c" { graph.set_current(c) }
                if event == "check" {
                    if graph.current() == c && graph.loaded(b) && !graph.loaded(a) && graph.distance(a) == 2 {
                        note("ok;")
                    }
                }
            })
            "#,
            "examples/_room_graph_test.mms",
        )
        .unwrap();
    advance(&mut scene, &clock);
    let world = &scene.world;
    // From a: a and b loaded, c (two links away) hidden; the door shows
    // while either of its rooms is loaded.
    assert!(!world.render_hidden_under(named(world, "a_prop")));
    assert!(!world.render_hidden_under(named(world, "b_prop")));
    assert!(world.render_hidden_under(named(world, "c_prop")));
    assert!(!world.render_hidden_under(named(world, "door")));
    // adopt: c took far_view's place, far_view kept its parent frame.
    let c = named(world, "room_c");
    assert_eq!(world.parent_of(named(world, "far_view")), Some(c));
    assert_eq!(world.parent_of(c), Some(named(world, "elsewhere")));
    assert!(world.render_hidden_under(named(world, "far_view")));

    for name in ["to_c", "check"] {
        scene.command_queue.push_event(
            named(&scene.world, "room_events"),
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
        advance(&mut scene, &clock);
    }
    advance(&mut scene, &clock);
    let world = &scene.world;
    assert!(world.render_hidden_under(named(world, "a_prop")));
    assert!(!world.render_hidden_under(named(world, "c_prop")));
    assert!(!world.render_hidden_under(named(world, "door")));
    let log = log(world);
    assert!(log.contains("c true;"), "{log}");
    assert!(log.contains("changed;"), "{log}");
    assert!(log.contains("ok;"), "{log}");
}

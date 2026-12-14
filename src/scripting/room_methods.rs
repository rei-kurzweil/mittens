//! Script methods on live Room and RoomGraph components
//! (docs/task/room-system-distance-streaming.md). The graph's state lives on
//! its component, so these read and change it directly; RoomSystem applies
//! the changes and signals them on its next tick.

use std::collections::HashMap;

use crate::engine::ecs::component::{RoomComponent, RoomGraphComponent, RoomLinkSpec};
use crate::scripting::component_registry::arg_component_ref;
use crate::engine::ecs::system::room_system::{region_box, resolve_ref, room_contains, room_regions};
use crate::engine::ecs::{ComponentId, World};
use crate::scripting::object::Value;

/// Handle a Room or RoomGraph method; `None` for anything else.
pub(crate) fn invoke(
    world: &mut World,
    id: ComponentId,
    component_type: &str,
    method: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    // Anything else (attach, is_alive, ...) falls through to the common methods.
    match (component_type, method) {
        ("Room" | "room", "loaded") => Some(room_method(world, id, method)),
        ("Room" | "room", "adopt") => Some(adopt(world, id, args)),
        (
            "RoomGraph" | "room_graph",
            "current" | "loaded" | "distance" | "rooms" | "links" | "locate" | "set_current"
            | "hold" | "release" | "view_from" | "link" | "unlink",
        ) => Some(graph_method(world, id, method, args)),
        _ => None,
    }
}

fn room_method(world: &World, id: ComponentId, method: &str) -> Result<Value, String> {
    let room = world
        .get_component_by_id_as::<RoomComponent>(id)
        .ok_or("Room: not a room")?;
    match method {
        "loaded" => Ok(Value::Bool(room.loaded)),
        _ => Err(format!("Room: unknown method '{method}'")),
    }
}

/// `room.adopt(node)`: the room takes `node`'s place under its parent and
/// `node` moves under the room, so it keeps its frame and becomes contents.
fn adopt(world: &mut World, id: ComponentId, args: &[Value]) -> Result<Value, String> {
    let [Value::ComponentObject { id: node, .. }] = args else {
        return Err("Room.adopt: expected one component".into());
    };
    if world.get_component_by_id_as::<RoomComponent>(id).is_none() {
        return Err("Room.adopt: not a room".into());
    }
    if let Some(parent) = world.parent_of(*node) {
        if parent != id {
            world
                .add_child(parent, id)
                .map_err(|error| format!("Room.adopt: {error}"))?;
        }
    }
    world
        .add_child(id, *node)
        .map_err(|error| format!("Room.adopt: {error}"))?;
    Ok(Value::Null)
}

fn room_value(id: ComponentId) -> Value {
    Value::ComponentObject {
        id,
        component_type: "Room".into(),
    }
}

fn room_arg(args: &[Value], i: usize, method: &str) -> Result<Option<ComponentId>, String> {
    match args.get(i) {
        Some(Value::ComponentObject { id, .. }) => Ok(Some(*id)),
        Some(Value::Null) | None => Ok(None),
        Some(other) => Err(format!("RoomGraph.{method}: expected a Room, got {other:?}")),
    }
}

fn number_arg(args: &[Value], i: usize, method: &str) -> Result<f64, String> {
    match args.get(i) {
        Some(Value::Number(n)) => Ok(*n),
        other => Err(format!("RoomGraph.{method}: expected a number, got {other:?}")),
    }
}

fn graph_method(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<Value, String> {
    if world.get_component_by_id_as::<RoomGraphComponent>(id).is_none() {
        return Err("RoomGraph: not a room graph".into());
    }
    match method {
        "rooms" => return Ok(rooms(world, id)),
        // link(a, b, part?, data?) / unlink(a, b): change the declared links;
        // RoomSystem resolves them again on its next tick.
        "link" => {
            let a = arg_component_ref(world, args, 0)?;
            let b = arg_component_ref(world, args, 1)?;
            let part = match args.get(2) {
                None | Some(Value::Null) => None,
                Some(_) => Some(arg_component_ref(world, args, 2)?),
            };
            // Link the rooms now too, so rooms(), current() and set_current()
            // see them before RoomSystem's next tick resolves everything.
            let is_room = |room: &ComponentId| world.get_component_by_id_as::<RoomComponent>(*room).is_some();
            let rooms = resolve_ref(world, &a, id)
                .zip(resolve_ref(world, &b, id))
                .filter(|(ra, rb)| is_room(ra) && is_room(rb));
            let part_id = part.as_ref().and_then(|part| resolve_ref(world, part, id));
            let graph = world
                .get_component_by_id_as_mut::<RoomGraphComponent>(id)
                .expect("checked room graph");
            graph.links.push(RoomLinkSpec { a, b, part });
            graph.runtime.resolved_at = None;
            if let Some((ra, rb)) = rooms {
                graph
                    .runtime
                    .core
                    .link(ra, rb)
                    .map_err(|error| format!("RoomGraph.link: {error:?}"))?;
                if let Some(part) = part_id {
                    graph.runtime.parts.push((ra, rb, part));
                }
            }
            return Ok(Value::Null);
        }
        "unlink" => {
            let a = arg_component_ref(world, args, 0)?;
            let b = arg_component_ref(world, args, 1)?;
            let graph = world
                .get_component_by_id_as_mut::<RoomGraphComponent>(id)
                .expect("checked room graph");
            graph
                .links
                .retain(|link| !((link.a == a && link.b == b) || (link.a == b && link.b == a)));
            graph.runtime.resolved_at = None;
            return Ok(Value::Null);
        }
        "locate" => {
            let point = match args.first() {
                Some(Value::Array(items)) if items.len() == 3 => {
                    let mut point = [0.0f32; 3];
                    for (slot, item) in point.iter_mut().zip(items) {
                        let Value::Number(n) = item else {
                            return Err("RoomGraph.locate: expected [x, y, z]".into());
                        };
                        *slot = *n as f32;
                    }
                    point
                }
                _ => return Err("RoomGraph.locate: expected [x, y, z]".into()),
            };
            let world: &World = world;
            let graph = world
                .get_component_by_id_as::<RoomGraphComponent>(id)
                .expect("checked room graph");
            let found = graph
                .runtime
                .core
                .rooms()
                .find(|&room| room_contains(world, room, point));
            return Ok(found.map_or(Value::Null, room_value));
        }
        _ => {}
    }

    // set_current, hold and view_from take any Room: one not linked yet
    // joins the graph on its own (an "outside" that unloads the rest).
    let joining = match method {
        "set_current" | "hold" | "view_from" => room_arg(args, 0, method)?,
        _ => None,
    };
    if let Some(room) = joining {
        if world.get_component_by_id_as::<RoomComponent>(room).is_none() {
            return Err(format!("RoomGraph.{method}: expected a Room"));
        }
    }

    let graph = world
        .get_component_by_id_as_mut::<RoomGraphComponent>(id)
        .expect("checked room graph");
    let runtime = &mut graph.runtime;
    if let Some(room) = joining {
        runtime
            .core
            .add_room(room)
            .map_err(|error| format!("RoomGraph.{method}: {error:?}"))?;
    }
    match method {
        "current" => Ok(runtime.core.current().map_or(Value::Null, room_value)),
        "loaded" => {
            let room = room_arg(args, 0, method)?;
            Ok(Value::Bool(room.is_some_and(|room| runtime.core.is_loaded(&room))))
        }
        "distance" => {
            let room = room_arg(args, 0, method)?;
            let hops = room.and_then(|room| runtime.core.distance(&room));
            Ok(Value::Number(hops.map_or(-1.0, f64::from)))
        }
        "links" => Ok(Value::Array(
            runtime
                .core
                .links()
                .map(|(a, b)| Value::Array(vec![room_value(a), room_value(b)]))
                .collect(),
        )),
        "set_current" => {
            let room = room_arg(args, 0, method)?.ok_or("RoomGraph.set_current: expected a Room")?;
            if let Some(change) = runtime.core.set_current(room) {
                runtime.pending_changes.push(change);
            }
            Ok(Value::Null)
        }
        "hold" => {
            let room = room_arg(args, 0, method)?.ok_or("RoomGraph.hold: expected a Room")?;
            runtime.core.hold_for(room, number_arg(args, 1, method)?);
            Ok(Value::Null)
        }
        "release" => {
            let room = room_arg(args, 0, method)?.ok_or("RoomGraph.release: expected a Room")?;
            runtime.core.release(room, number_arg(args, 1, method)?);
            Ok(Value::Null)
        }
        "view_from" => {
            runtime.view_from = room_arg(args, 0, method)?;
            Ok(Value::Null)
        }
        _ => Err(format!("RoomGraph: unknown method '{method}'")),
    }
}

/// One record per room: { room, name, label, links, loaded, boxes }, with
/// `boxes` the region zones' world boxes as [x0, x1, y0, y1, z0, z1].
fn rooms(world: &World, id: ComponentId) -> Value {
    let graph = world
        .get_component_by_id_as::<RoomGraphComponent>(id)
        .expect("checked room graph");
    let core = &graph.runtime.core;
    let mut neighbors: HashMap<ComponentId, Vec<Value>> = HashMap::new();
    for (a, b) in core.links() {
        neighbors.entry(a).or_default().push(room_value(b));
        neighbors.entry(b).or_default().push(room_value(a));
    }
    let records = core
        .rooms()
        .map(|room| {
            let text = |value: Option<&str>| value.map_or(Value::Null, |s| Value::String(s.into()));
            let label = world
                .get_component_by_id_as::<RoomComponent>(room)
                .and_then(|component| component.label.as_deref());
            let boxes = room_regions(world, room)
                .into_iter()
                .filter_map(|zone| region_box(world, zone))
                .map(|b| Value::Array(b.iter().map(|&v| Value::Number(v as f64)).collect()))
                .collect();
            Value::Map(HashMap::from([
                ("room".into(), room_value(room)),
                ("name".into(), text(world.component_label(room))),
                ("label".into(), text(label)),
                ("links".into(), Value::Array(neighbors.remove(&room).unwrap_or_default())),
                ("loaded".into(), Value::Bool(core.is_loaded(&room))),
                ("boxes".into(), Value::Array(boxes)),
            ]))
        })
        .collect();
    Value::Array(records)
}

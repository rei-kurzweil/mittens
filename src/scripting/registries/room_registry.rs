//! Room and RoomGraph bindings (docs/task/room-system-distance-streaming.md).
use super::{ComponentId, Value, World, arg_component_ref, arg_component_ref_vec, arg_str, arg_u32};
use crate::engine::ecs::component::{RoomComponent, RoomGraphComponent};

pub(super) fn create_room(
    world: &mut World,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    let mut room = RoomComponent::new();
    if let Some(method) = ctor {
        room = apply_room(world, room, method, args)?;
    }
    Ok(world.add_component(room))
}

pub(super) fn apply_room(
    world: &World,
    room: RoomComponent,
    method: &str,
    args: &[Value],
) -> Result<RoomComponent, String> {
    // region and with take one component or an array of them.
    Ok(match method {
        "region" => arg_component_ref_vec(world, args, 0)?
            .into_iter()
            .fold(room, RoomComponent::region),
        "with" => arg_component_ref_vec(world, args, 0)?
            .into_iter()
            .fold(room, RoomComponent::with),
        "label" => room.label(arg_str(args, 0)?),
        _ => return Err(format!("Room: unknown builder '{method}'")),
    })
}

pub(super) fn create_graph(
    world: &mut World,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    let mut graph = RoomGraphComponent::new();
    if let Some(method) = ctor {
        graph = apply_graph(world, graph, method, args)?;
    }
    Ok(world.add_component(graph))
}

pub(super) fn apply_graph(
    world: &World,
    graph: RoomGraphComponent,
    method: &str,
    args: &[Value],
) -> Result<RoomGraphComponent, String> {
    Ok(match method {
        "load_distance" => graph.load_distance(arg_u32(args, 0)?),
        "min_load_distance" => graph.min_load_distance(arg_u32(args, 0)?),
        "max_load_distance" => graph.max_load_distance(arg_u32(args, 0)?),
        // link(a, b, part?, data?): the data table is reserved for per-link
        // settings and not read yet.
        "link" => {
            let a = arg_component_ref(world, args, 0)?;
            let b = arg_component_ref(world, args, 1)?;
            let part = match args.get(2) {
                None | Some(Value::Null) => None,
                Some(_) => Some(arg_component_ref(world, args, 2)?),
            };
            graph.link(a, b, part)
        }
        _ => return Err(format!("RoomGraph: unknown builder '{method}'")),
    })
}

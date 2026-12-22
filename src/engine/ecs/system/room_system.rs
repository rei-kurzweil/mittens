//! RoomSystem: drives each RoomGraph from where the viewer is.
//!
//! Each frame it tests the viewer's position (the active camera, the XR
//! head in VR) against every room's region zones, feeds the result to the
//! graph's core (room_graph_core.rs), hides the rooms that aren't loaded
//! and the link parts with neither room loaded (World's room-hidden roots,
//! apart from script `set_rendered` switches), and signals `RoomChanged` on
//! the graph and `RoomLoaded` on each room that changed. Links, regions and
//! `with` rooms are resolved again only when the world's structure changes.
//! See docs/task/room-system-distance-streaming.md.

use std::collections::{HashMap, HashSet};

use crate::engine::ecs::component::{
    ComponentRef, QueryRootMode, RoomComponent, RoomGraphComponent, resolve_component_ref,
};
use crate::engine::ecs::system::collision_geometry;
use crate::engine::ecs::system::room_graph_core::RoomMask;
use crate::engine::ecs::system::zone_query::{self, ZoneRelation};
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};

#[derive(Debug, Default)]
pub struct RoomSystem {
    /// The graphics setting's offset to every graph's load distance.
    load_offset: i32,
    graphs: Vec<ComponentId>,
    /// Each room's region zones.
    regions: HashMap<ComponentId, Vec<ComponentId>>,
    /// `World::query_revision` the above were resolved at.
    resolved_at: Option<u64>,
}

impl RoomSystem {
    /// Links added to every graph's load distance (GraphicsSettings.rooms),
    /// each graph keeping within its own min and max.
    pub fn set_load_offset(&mut self, offset: i32) {
        self.load_offset = offset;
    }

    /// `viewer`: the main viewer's world position, if there is one.
    pub fn tick(
        &mut self,
        world: &mut World,
        viewer: Option<[f32; 3]>,
        dt_sec: f32,
        emit: &mut dyn SignalEmitter,
    ) {
        let revision = world.query_revision();
        // A builder call on a live graph changes its links without a new
        // world revision; it clears the graph's resolved_at instead.
        let relinked = self.graphs.iter().any(|&graph| {
            world
                .get_component_by_id_as::<RoomGraphComponent>(graph)
                .is_some_and(|graph| graph.runtime.resolved_at.is_none())
        });
        if self.resolved_at != Some(revision) || relinked {
            self.resolve(world, revision);
            self.resolved_at = Some(revision);
        }
        if self.graphs.is_empty() {
            world.set_room_hidden_roots(HashSet::new());
            return;
        }
        let mut hidden = HashSet::new();
        for &graph_id in &self.graphs {
            let Some(graph) = world.get_component_by_id_as::<RoomGraphComponent>(graph_id) else {
                continue;
            };
            let rooms: Vec<(ComponentId, RoomMask)> = graph
                .runtime
                .core
                .rooms()
                .map(|room| (room, graph.runtime.core.mask_of(&room)))
                .collect();
            let capture = graph
                .runtime
                .view_from
                .map_or(0, |room| graph.runtime.core.mask_of(&room));
            let occupied = match viewer {
                Some(point) => {
                    let world: &World = world;
                    rooms
                        .iter()
                        .filter(|(room, _)| self.contains(world, *room, point))
                        .fold(0, |mask, (_, bit)| mask | bit)
                }
                None => 0,
            };

            let Some(graph) = world.get_component_by_id_as_mut::<RoomGraphComponent>(graph_id)
            else {
                continue;
            };
            let load_distance = graph.effective_load_distance(self.load_offset);
            let runtime = &mut graph.runtime;
            runtime.core.set_load_distance(load_distance);
            let mut changes = std::mem::take(&mut runtime.pending_changes);
            changes.extend(runtime.core.set_viewer_rooms(occupied));
            runtime.core.set_capture_rooms(capture);
            runtime.core.advance(dt_sec as f64);
            let update = runtime.core.update();
            let loaded = runtime.core.loaded_mask();
            hidden.extend(
                rooms
                    .iter()
                    .filter(|(_, bit)| loaded & bit == 0)
                    .map(|(room, _)| *room),
            );
            for &(a, b, part) in &runtime.parts {
                let either = runtime.core.mask_of(&a) | runtime.core.mask_of(&b);
                if loaded & either == 0 {
                    hidden.insert(part);
                }
            }
            let switched: Vec<(ComponentId, bool)> = runtime
                .core
                .rooms_in(update.loaded)
                .map(|room| (room, true))
                .chain(runtime.core.rooms_in(update.unloaded).map(|room| (room, false)))
                .collect();

            for (from, to) in changes {
                emit.push_event(
                    graph_id,
                    EventSignal::RoomChanged {
                        graph: graph_id,
                        from,
                        to,
                    },
                );
            }
            for (room, on) in switched {
                if let Some(component) = world.get_component_by_id_as_mut::<RoomComponent>(room) {
                    component.loaded = on;
                }
                emit.push_event(
                    room,
                    EventSignal::RoomLoaded {
                        graph: graph_id,
                        room,
                        loaded: on,
                    },
                );
            }
        }
        world.set_room_hidden_roots(hidden);
    }

    /// Whether any of `room`'s regions holds `point` (world space).
    fn contains(&self, world: &World, room: ComponentId, point: [f32; 3]) -> bool {
        self.regions.get(&room).is_some_and(|zones| {
            zones.iter().any(|&zone| {
                zone_query::classify_point(world, zone, point)
                    .is_ok_and(|relation| relation != ZoneRelation::Outside)
            })
        })
    }

    /// Resolve every graph's links and parts, and every room's regions and
    /// `with` rooms, keeping each graph's current room and holds.
    fn resolve(&mut self, world: &mut World, revision: u64) {
        self.graphs = world.ids_of::<RoomGraphComponent>().collect();
        self.regions.clear();
        let rooms: Vec<ComponentId> = world.ids_of::<RoomComponent>().collect();
        let mut withs: HashMap<ComponentId, Vec<ComponentId>> = HashMap::new();
        for &room in &rooms {
            let Some(component) = world.get_component_by_id_as::<RoomComponent>(room) else {
                continue;
            };
            let regions = resolve_all(world, &component.regions, room);
            let with = resolve_all(world, &component.with, room);
            self.regions.insert(room, regions);
            withs.insert(room, with);
        }
        for &graph_id in &self.graphs {
            let Some(graph) = world.get_component_by_id_as::<RoomGraphComponent>(graph_id) else {
                continue;
            };
            let mut pairs = Vec::new();
            let mut parts = Vec::new();
            for link in &graph.links {
                let a = resolve_ref(world, &link.a, graph_id);
                let b = resolve_ref(world, &link.b, graph_id);
                let (Some(a), Some(b)) = (a, b) else {
                    continue;
                };
                // Only rooms can be linked; anything else is a mistake.
                if world.get_component_by_id_as::<RoomComponent>(a).is_none()
                    || world.get_component_by_id_as::<RoomComponent>(b).is_none()
                {
                    eprintln!("[RoomSystem] RoomGraph.link: both ends must be Rooms");
                    continue;
                }
                pairs.push((a, b));
                if let Some(part) = link.part.as_ref().and_then(|part| resolve_ref(world, part, graph_id)) {
                    parts.push((a, b, part));
                }
            }
            let load_distance = graph.effective_load_distance(self.load_offset);

            let Some(graph) = world.get_component_by_id_as_mut::<RoomGraphComponent>(graph_id)
            else {
                continue;
            };
            let core = &mut graph.runtime.core;
            // Rooms without links (added by set_current or hold) stay; only
            // removed Room components leave.
            let gone: Vec<ComponentId> = core
                .rooms()
                .filter(|room| !rooms.contains(room))
                .collect();
            for room in gone {
                core.remove_room(room);
            }
            core.clear_links();
            for &(a, b) in &pairs {
                if let Err(error) = core.link(a, b) {
                    eprintln!("[RoomSystem] RoomGraph.link: {error:?}");
                }
            }
            for (room, with) in &withs {
                core.set_with(*room, with);
            }
            core.set_load_distance(load_distance);
            graph.runtime.parts = parts;
            graph.runtime.resolved_at = Some(revision);
        }
    }
}

pub(crate) fn resolve_ref(
    world: &World,
    source: &ComponentRef,
    owner: ComponentId,
) -> Option<ComponentId> {
    resolve_component_ref(
        world,
        source,
        Some(owner),
        QueryRootMode::ParentScope { levels_up: 1 },
    )
}

fn resolve_all(world: &World, sources: &[ComponentRef], owner: ComponentId) -> Vec<ComponentId> {
    sources
        .iter()
        .filter_map(|source| resolve_ref(world, source, owner))
        .collect()
}

/// The world-space box of a region zone, as [x0, x1, y0, y1, z0, z1].
pub(crate) fn region_box(world: &World, zone: ComponentId) -> Option<[f32; 6]> {
    let (shape, frame) = zone_query::zone_shape_frame(world, zone).ok()?;
    let (min, max) = collision_geometry::transformed_aabb(shape, frame);
    Some([min[0], max[0], min[1], max[1], min[2], max[2]])
}

/// The region zones of `room`.
pub(crate) fn room_regions(world: &World, room: ComponentId) -> Vec<ComponentId> {
    world
        .get_component_by_id_as::<RoomComponent>(room)
        .map(|component| resolve_all(world, &component.regions, room))
        .unwrap_or_default()
}

/// Whether one of `room`'s regions holds `point` (world space).
pub(crate) fn room_contains(world: &World, room: ComponentId, point: [f32; 3]) -> bool {
    room_regions(world, room).into_iter().any(|zone| {
        zone_query::classify_point(world, zone, point)
            .is_ok_and(|relation| relation != ZoneRelation::Outside)
    })
}

# Raycast contexts

Status: slices 1 and 2 implemented 2026-12-23, unbuilt (no toolchain where
they were written): `RaycastContextComponent` / `RaycastContext`, the context
sets in `raycast_context.rs` (a child module of `bvh_system.rs`), and the
Line 1 cars' poles and handles in a context with a reach zone. Slice 3 not
started.

What landed:
- `RaycastContext.reach_zone(zone)`: raycastable renderables and zones under
  it (nearest enabled ancestor context) are kept in its frame's coordinates
  (its nearest transform), out of `BvhSystem`'s world shapes. A set's tree is
  rebuilt at the end of a flush when targets are added or removed (taking
  every bound afresh then), refitted when something between the frame and a
  target moves.
- `BvhSystem::queue_moved_targets` (from the transform change dispatch) and
  `queue_transform_subtree` skip targets in contexts whose frame is the
  moved transform or below it: a moving car queues nothing for them.
- `BvhSystem::raycast_target_candidates_in(world, ...)`: the world's
  candidates plus each context's whose reach zone holds the ray's origin
  (no zone: always), sorted by t. `cast_against_renderables_bvh` (pointer,
  grip and climbing rays) uses it; the narrow phase is unchanged, since it
  already tests each target with its own world matrix.
- `has_index` counts contexts, so a scene whose only targets are in contexts
  doesn't fall back to the ungated brute-force scan.
- Zones with a `frame_source` stay in the world index.
- Tests (`raycast_context.rs`):
  `a_context_target_is_hit_only_by_rays_from_inside_its_reach`,
  `moving_the_vehicle_refits_nothing_and_rays_follow_it`.

Profile (`tests/moving_raycast_refit_profile.rs`, three moving cars, a
GTX 1080 machine): before contexts 968 world targets, 1.618 ms a frame;
with contexts 374 targets, 1.300 ms, but still ~2800 ids queued a frame
(every renderable and zone under a moved car; only 374 are entries) and a
per-target context check that made it slower than without the poles' targets
(1.155 ms). So `queue_moved_targets` now caches, per moved transform, just
the targets a move changes (world entries, and context targets whose context
doesn't ride the move), rebuilt when the world's topology
(`query_revision`) or the index's membership changes: a car moving every
frame queues its ~125 entries and checks nothing.

2026-12-27, unbuilt: the cars' fixed structure (floor, shell, glass, seats,
gangways) is in a second context per car with no reach zone, so every ray
searches it. The cars' pointer index refits were most of what the moving train
added to `ray_gesture_input` (0.17 to 0.59 ms). Cabinets, guns and the front's
sliding panels stay out of it, for the first limit below.

Known limits: a target reparented out of its context stays in that context's
index, so don't put anything that can be picked up in one; a context added or enabled after its targets registered
doesn't take them (they stay in the world index); the brute-force fallback
(used only with no index at all) ignores reach zones.

Related: [collision contexts and vehicle carry](collision-contexts-and-vehicle-carry.md),
[TTC Line 1 Rocket cars](ttc-rocket-cars.md) (item 11: climbable poles and
handles).

## Problem

The raycast index (`BvhSystem`, `bvh_system.rs`) stores world-space bounds of
raycastable renderables and zones. A moving vehicle changes every one of its
targets' world bounds each frame, so each is refitted every frame.

Line 1's cars make it pressing: the poles and handles are `Climbable` so a
rider can grab them, and for a merged part to be a raycast target its
CombineMesh must keep its parts (`keep_transforms`). That is about 150
targets per car, refitted every frame while the train moves, on top of the
car's breakable walls, windows and doors, whose zones are already
raycastable.

Collision has the same shape of problem and already solved it: a vehicle's
interior surfaces live in a CollisionContext, stored once in the vehicle's
frame, and moving the vehicle changes no geometry.

## How collision contexts work today

`StaticContactSystem` (`static_contact_system.rs`) over
`CollidableBvh::with_contexts()` (`collidable_bvh.rs`):

- Storage: the world tree, plus a `ContextSet` per context: its frame, its
  surfaces in the frame's coordinates, and a small BVH built lazily (scanned
  while small or dirty). A surface belongs to the nearest enabled
  CollisionContext above it (`home_context`).
- Query policy, per mover: its outbound context (a carried rider's deck, set
  by `apply_carry`); overlay contexts (queried by every mover within
  `OVERLAY_REACH` of the context's frame origin, `add_overlays`); passthrough
  (also the world, minus the vehicle's own exterior).
- Each query runs once per `Space` (context, to-space and to-world matrices,
  exclusion): a mover's position goes into the space, a correction comes back
  out.
- Leg IK reads the same sets (`support_index`, `context_query_support`).

## Design

A raycast context holds a vehicle's ray targets in its frame's coordinates,
out of the world index, and a reach zone that gates it:

1. Gate: a ray whose origin is inside a context's reach zone (tested in the
   context's frame) also searches that context. Outside it, the context
   doesn't exist for that ray.
2. Broad phase per space: the world index as now; for each gated context,
   its own small index in local space, with the ray transformed into the
   frame.
3. Mid phase (unchanged): a triangle mesh target's own triangle index.
4. Narrow phase (unchanged): exact ray against box, capsule or triangle, in
   the space's coordinates; the hit point and normal transformed back to
   world, the distance compared across spaces.

This is the two-level structure of hardware ray tracing (instances with
transforms over bottom-level structures built once in local space), except
the top level is a gate from the ray's origin, not a world-space index of
instance bounds. Nothing is refitted as a vehicle moves: the cost is one
point-in-zone test per ray per context (cull contexts by distance first if
there are many).

The reach zone is the car plus an arm's length: grabbing is arm's length, so
someone on the platform can reach through a doorway for a pole and someone
inside reaches everything. Shrinking the zone to the car's inside gives
"grippable only from inside" for free.

Not covered: long rays from far away (a laser pointer from across the
platform, a shot) don't see a context's targets. Keep a vehicle's exterior
(walls, windows, doors) in the world index, so it stays shootable from
anywhere; only things you reach for (poles, handles, seats' grab points) go
in the context.

## Shared pattern with collision contexts

Mirror the structure rather than merge the systems:

- Storage: a local set per context (frame, targets in local coordinates,
  lazily built BVH, dirty flag), membership by tree position. One generic
  set over the target type (collision `Surface`, raycast AABB target) if it
  stays simple.
- Query policy, a property of the context, not of the query code:
  - outbound: only queriers pointed at it (carried riders);
  - zone (overlay): any querier inside its reach zone;
  - passthrough: those inside also see the world.
- `Space` (context, to-space, to-world, exclusion) lifted out of
  `static_contact_system.rs` for both.

Collision overlays could later take the same zone instead of the fixed
`OVERLAY_REACH` radius about the frame origin (a long car is badly served by
a sphere), so both kinds of context share one activation rule: a context is
active for a query if the querier is in its zone or pointed at it.

Whether a vehicle declares one context holding both its collision surfaces
and its ray targets (each in its own local index) or two components is open;
the boundary (everything under the vehicle's frame) and the reason (cost
independent of motion) are the same.

API sketch (names open):

```mms parse-only
let reach = Zone.cube([2.5, 2.0, 8.5]).at(reach_frame) { name = "car_reach" }
RaycastContext.reach_zone(reach) {
    poles_and_handles
}
```

## Slices

1. Raycast context with a reach zone: targets under it are registered in
   its local set, not the world index. `RayCastSystem` tests each ray's
   origin against contexts' zones and adds matching contexts as spaces.
   Grab, climb and pointer hover go through it unchanged (they consume
   hits). Hits report the same renderable / zone ids as today.
2. Line 1 cars: poles and handles go in a raycast context with a reach zone
   (car plus about 0.8 m). Keep `keep_transforms` on their batches (a merged
   part is a target only then), now without world refits.
3. Lift `Space` and the local set for both systems; collision overlays take
   a zone.

Later: a world-space top level for contexts that long rays must see (one
refit per moving context per frame), only if something needs it.

## Validation

- Tests: a ray from inside a moving context's zone hits a target under it at
  the right world point; a ray from outside the zone misses it; moving the
  context's frame queues no raycast BVH refits for its targets.
- `tests/moving_raycast_refit_profile.rs` (ignored; `cargo test --release
  --test moving_raycast_refit_profile -- --ignored --nocapture`): three
  moving cars, the raycast index's moved targets and flush time per frame,
  with the poles and handles raycastable (now), without them (about what a
  context leaves in the world index), and stopped. Once contexts exist, phase
  A should match B.
- `CAT_PROFILE_SPATIAL=1` on Line 1 with the train moving: BVH refit counts
  drop by the cars' pole and handle targets.
- Focus 3: grab a pole from inside a moving car, and from the platform
  through an open doorway; a pointer from across the platform doesn't
  highlight interior poles.

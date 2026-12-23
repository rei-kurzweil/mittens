# Transform fan-out map and example

Status: map written 2026-12-23 from a read of the code; example slice 1
(`examples/transform-fan-out.mms`, a 3D graph with switchable layouts)
written, not yet run. Slice 2 not started.

Related: [transform change fan-out](../bugs/transform-change-fan-out.md)
(the push side, its four walks and step 1's fix),
[compact transform tree](compact-transform-tree.md),
[raycast contexts](raycast-contexts.md).

## Why

Moving three Line 1 cars costs about 1 ms of update a frame
(`tests/moving_raycast_refit_profile.rs`); raycasting is now a small part of
it. Everything a transform write sets off needs to be visible in one place
before more of it is cut: what runs at once, what runs on every node below,
and what reads the result later in the frame.

## The map

Paths: `sys/` is `src/engine/ecs/system/`; update lines are
`sys/system_world_update.rs`.

### Writes

- Intents through `RxMutationExecutor` (`signals/mutation_executor.rs`):
  `RegisterTransform` and `UpdateTransformWorld` call `transform_changed`;
  `UpdateTransform`, `PatchTransformTrs`, `SetTransformTrs` and
  `RemoveTransform` go through `SystemWorld::update_transform`, which starts
  a transition instead when the node has a `TransitionComponent`, else
  `apply_transform_immediate`.
- Transitions: `tick_transition_runtime`, 6 times a frame.
- Systems writing directly and passing roots to `transform_changed_batch`:
  static contacts, the carry, velocity (which also sends an `UpdateTransform`
  with the same values), gizmos, ragdoll, secondary motion, IK.
- MMS callbacks run after `SystemWorld::tick` (`universe.rs`): their writes
  update visuals this frame, but contacts, the raycast index, zones, LOD and
  rooms only see them next frame.
- No transform-changed signal exists: scripts can't listen for motion, only
  poll or use derived events (Zone*, Room*, Ray*).

### At once (push), in order (`sys/system_world_transform.rs`)

1. `TransformSystem::transform_changed`: the ancestor chain's world
   matrices, then `propagate_subtree` over the compact tree; lights below
   (ancestor index); transform-parent and inverse-local dependents, each
   propagated again. Operator nodes (sample, hinge, fit, inverse local,
   fork) take their own branches.
2. Per node in `propagate_subtree` (`visit_child`): effective local
   (layout placement), `set_matrix_world` through the mutable accessor,
   which notes the node in every collision contact feed; the active window
   camera (`Camera3D`) re-published; a renderable's model pushed to
   `VisualWorld` (`update_model`), which marks the whole instance buffer
   dirty; operator evaluation.
3. `SkinnedMeshSystem::transform_subtree_changed`: marks rigs dirty only.
4. The raycast index: `queue_moved_targets` (cached per moved node) or the
   subtree walk; applied at the next `bvh.tick`.

Physics substeps run under `transform_deferral`: matrices only, then one
full replay per moved root after the last substep.

### Later (pull), by frame phase

| Line | Reader | How it finds motion |
|---|---|---|
| 250, 665 | skin palettes | dirty rigs |
| 257, 406 | raycast index flush | queued targets; zones with a `frame_source` refit every flush |
| 266, substeps, 387 | static contacts (`CollidableBvh::sync`) | drains the contact feed (one entry per propagated node); movers re-read every pass |
| substeps | velocity | every `VelocityComponent` |
| substeps | carry | every deck's world matrix, every step |
| 317-325 | multiplayer probes and blends | each probe or blend |
| 392, 745 | XR eye cameras | rig matrices |
| 410-421 | pointer raycasts | the index as of 406 |
| 471-580 | IK | bone matrices between writes; leg IK syncs contacts |
| 631-645 | secondary motion | every chain, every frame |
| 682 | view follow | every follower, sends `UpdateTransform` every frame even when still |
| 709 | LOD | every LOD against the viewer |
| 717-719 | particles, tube trails | every owner |
| 727 | zone observation | every sensor x every mover, no index |
| 732 | rooms | every room region against the viewer |
| 753 | mirrors | every mirror |
| end | audio spatial | every output |
| render prep | instance buffers | rebuilt whole if any renderable moved |

### Hotspots

1. The contact feed grows by propagated nodes, not moved roots: every bone
   IK or springs write is a set insert per feed (two feeds), then a lookup
   in `sync`; a rarely synced feed can overflow and force a full refresh.
2. One moved renderable rebuilds the whole instance buffers (opaque,
   outline, background, cutout, overlay).
3. View follow fans out every follower every frame, moved or not.
4. Rescan-every-frame readers: zone observation (O(sensors x movers)),
   LOD, rooms, particles, mirrors, audio, carry decks.
5. Scripts' writes reach physics and queries a frame late.
6. Velocity writes each body twice (direct and an intent).
7. The raycast index flushes twice a frame; later writes (IK, springs,
   scripts) reach pointer rays next frame.
8. `TransformSystem::tick` is a no-op despite update.rs comments.

### Tickets

- [Contact feed: note moved roots](contact-feed-moved-roots.md) (hotspot 1)
- [Partial instance-buffer uploads](partial-instance-uploads.md) (hotspot 2)
- [Indexed scene queries: zones, LOD, rooms](indexed-scene-queries.md) (hotspot 4)
- [Script writes reach physics a frame late](script-writes-frame-lag.md) (hotspot 5)
- [Redundant transform writes](redundant-transform-writes.md) (hotspots 3, 6, 7, 8)

### Counters today

`Performance.get_timings_per_frame()` (MMS) returns frame timings: phase
milliseconds (as a "name ms, ..." string), physics steps and bodies, zone
sensors/movers/pairs, transform tree upkeep, skins and joints, signals.
The fan-out counters (changes, propagated nodes, BVH nodes) exist only in
the test build (`update_cpu_profile.rs`).

## Example

`examples/transform-fan-out.mms` (desktop): the map as a 3D node graph.
Cards are the nodes (click one for its detail, cost and source in the
panel on the right); edges are tubes routed along the axes with a quarter
arc at each corner (`R.helix_tube` with no height, turned into the corner's
plane), coloured by their source's group. A control panel on the left picks
the layout rule:

- flow: a row of cards per group, top to bottom (writes, at once, per node,
  read later, hotspots);
- depth: each group on its own plane, further back with each step from the
  write;
- stack: abstraction layers up Y (scripts and scene, systems, the transform
  core, indexes and data, proposals);
- timeline: along X by the update line it happens at, a lane per group.

Gold cards are hotspots (proposed next steps). Each node's group, layer and
frame position are in the example's `NODES` table; card text lives in
`assets/components/diagrams/transform_fan_out_notes.mms`.

Later: more rules in the panel (spacing, filters by group, highlight a
node's path), and animating between layouts instead of rebuilding.

### Slice 2: live counts

- `frame_timings` gains release-build counters: transform changes,
  propagated nodes, contact-feed entries, raycast index refits, instance
  buffer rebuilds, view-follow updates. `timings_table` returns them, and
  phases as a table as well as a string.
- Cards show their counter per frame, refreshed each second.
- A toggle moves a test rig (a "car" of N boxes, some raycastable, some
  collidable, some lit) so the counts change with what moves.

Validation: brushy check on the new scripts; the example loads; with the
rig moving, the counts match `tests/moving_raycast_refit_profile.rs`.

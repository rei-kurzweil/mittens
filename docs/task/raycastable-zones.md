# Raycastable zones

## Why

Hit and grab targets that are never drawn were invisible renderables:
`R.cube() { Opacity.opacity(0.0).multiple_layers() Raycastable.enabled() }`.
Each one was a visual instance, with transform publication, draw-cache
classification, a renderable BVH entry and a sorted multi-layer transparent
draw. In interceptor that last one also made every view ineligible for retained
scene commands (`command_reuse_blocked_sorted_transparency` 2 per frame), so
both eyes were recorded fresh each frame.

The player hitbox already had a `Zone.cube` of the same size for rocket sweeps,
next to an invisible cube for pistol rays.

## Slice 1 (done)

- A Zone with an enabled **direct** `Raycastable` child is a raycast target.
  Raycastables on ancestors do not make zones hittable.
- It is a BVH entry like a raycastable renderable. Each entry stores a
  `TargetKind` (`Renderable` or `Zone`), set when it is added, and
  `raycast_target_candidates` returns it with the ray/AABB candidates, so the
  narrow phase branches on the tag without a component lookup: meshes for
  renderables, the analytic shape (box, sphere, Y capsule) in the zone's
  frame for zones (`raycast_zones.rs`). From inside a shape the hit is the
  exit point, as for a mesh.
- Zone bounds come from `collision_geometry::transformed_aabb`. The transform
  tree lists zones with renderables (`bvh_targets`), so a moved ancestor
  queues them for refit; zones framed by `frame_source` refit every flush.
  Marker changes add or drop the entry; subtree removal drops it.
- The brute-force fallback (before the BVH has an index) checks a zone set
  beside `eligible_renderables`.
- The hit id is the zone, reported in `RayIntersected`'s `renderable` field;
  `PointerEvents` and `interaction_priority` come from the zone's marker.
- Raycast-only zones have no `Collidable`, so projectile sweeps (collidable
  index only) ignore them.
- Content: `player_hitbox.mms` (the rocket zone is the ray target),
  `energy_sheild.mms`, `shared_sta_launcher.mms` grip and
  `mitten_equipment.mms` pickup now use zones.
- The draw cache also skips opacity-0 instances without a custom material
  (`2a3fa5fa`) as a guard for other invisible renderables.

## Next

- Rename the BVH entry type (`RenderableAabb`) and the `queue_renderable_*`
  methods to target names, and `RayIntersected`'s `renderable` field to
  `target`, keeping scripts' `hit.renderable` as an alias.
- Zones with a triangle mesh (`triangle_collision::on`) could use it in the
  narrow phase, as `world_raycast` does.

## Consolidation candidates

- `world_raycast.rs` (scripts' line of sight, third-person camera) has its own
  ray-box and ray-sphere, entry-only and with capsules as boxes. Share the
  primitives with `raycast_zones.rs`, keeping its entry-only rule, once the
  camera behavior can be checked.

## raycast_system.rs split (proposal, per AGENTS.md)

`raycast_system.rs` is about 1,300 lines. It already has `climbing_raycast`,
`raycast_pointer` and `raycast_zones` submodules. Proposed next splits:

- `raycast_narrow_phase.rs`: `narrow_phase_accept`, triangle tests, inferred
  shapes and AABB helpers.
- `raycast_rays.rs`: cursor and parent-forward ray construction.
- Tests move beside their code.

`bvh_system.rs` (about 980 lines) could likewise move raycastable-marker
resolution (`find_raycastable_for_renderable`, `zone_raycastable`) to
`raycastable_markers.rs` and the queries (`raycast_*`, `query_*`) to
`bvh_queries.rs`, keeping the entry store and flush in place.

Keep the hot paths direct (no trait objects); measure pointer and laser rays
with `CAT_PROFILE_SPATIAL` before and after.

## Validation

- `raycast_zones.rs` tests: analytic shapes (entry, exit from inside, misses)
  and a scaled zone that becomes a `TargetKind::Zone` BVH entry and is hit
  without any renderable. `transform_tree.rs`: BVH targets below a node,
  zones included, match a world walk.
- `cargo test --release --lib` with the same failure set; interceptor and Sakura
  pistol hits, shield blocks and weapon grabs still work in play.
- Interceptor profile: `command_reuse_blocked_sorted_transparency` 0, fewer
  draws and visual instances.

## Measured (interceptor CPU profile, GTX 1080, MSAA 4x, 4,500 frames)

After `2a3fa5fa` (draw-cache skip), `89a893af` and `0abd3687` (zones as BVH
entries). Library tests: same 111 failures, 2 new tests pass.

| Mean per frame | 0 NPCs before | 0 NPCs after | 2 NPCs before | 2 NPCs after |
|---|---|---|---|---|
| CPU work | 7.59 ms | **3.17 ms** | 14.18 ms | **10.10 ms** |
| record/submit | 5.07 ms | **0.85 ms** | 6.42 ms | **2.25 ms** |
| `command_buffer_build` | 2.57 ms | 0.09 ms | 3.13 ms | 0.61 ms |
| GPU graphics | 3.87 ms | 3.01 ms | 4.79 ms | 4.61 ms |

- Scene reuse: `blocked_sorted_transparency` 2 → 0 per frame; hits 1.65,
  rebuilds 0.16 per frame (of 2 views). With NPCs, record/submit p95 is still
  7.5 ms: the frames that rebuild (structural draw-cache changes such as
  attaching weapons or lasers) record both eyes fresh.
- The NPC run had 14.5k world components against 12.6k before; the
  0-NPC run is unchanged. Not explained yet (more spawned effects?).

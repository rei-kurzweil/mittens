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

- A Zone with an enabled **direct** `Raycastable` child is a raycast target
  (`src/engine/ecs/system/raycast_zones.rs`). Raycastables on ancestors do
  not make zones hittable.
- Pointer rays (`raycast_pointer.rs`) and RayCast components
  (`RayCastSystem::tick`) test the ray against the zone's analytic shape in
  its frame, merge with renderable hits and sort by priority, then distance.
  From inside a shape the hit is the exit point, as for a mesh.
- The hit id is the zone, reported in the existing `renderable` field of
  `RayIntersected`; `PointerEvents` and `interaction_priority` come from the
  zone's marker as for a renderable.
- Zones are indexed when their marker registers or is removed, checked again
  on every cast, and pruned once per pointer tick.
- Raycast-only zones have no `Collidable`, so projectile sweeps (collidable
  index only) ignore them.
- Content: `player_hitbox.mms` (the rocket zone is the ray target),
  `energy_sheild.mms`, `shared_sta_launcher.mms` grip and
  `mitten_equipment.mms` pickup now use zones.
- The draw cache also skips opacity-0 instances without a custom material
  (`2a3fa5fa`) as a guard for other invisible renderables.

## Next: one raycast target type in the BVH

Store a common raycast target in the BVH, created from either a renderable or
a zone:

- `RaycastTarget { owner: ComponentId, shape: Mesh(CpuMeshHandle) |
  Analytic(CollisionShape) | Triangles(zone mesh) }`, with a world AABB from
  mesh bounds or `collision_geometry::transformed_aabb`.
- Refit from the transform tree's lists (renderables and raycastable zones),
  as the renderable refit does now.
- One narrow phase dispatching on the shape; the linear zone list in
  `raycast_zones.rs` goes away. Today it is fine for a few dozen zones.

## Consolidation candidates

- `world_raycast.rs` (scripts' line of sight, third-person camera) has its own
  ray-box and ray-sphere, entry-only and with capsules as boxes. Share the
  primitives with `raycast_zones.rs`, keeping its entry-only rule, once the
  camera behavior can be checked.
- The `RayIntersected` field `renderable` could be renamed `target`, with
  scripts' `hit.renderable` kept as an alias.

## raycast_system.rs split (proposal, per AGENTS.md)

`raycast_system.rs` is about 1,300 lines. It already has `climbing_raycast`,
`raycast_pointer` and `raycast_zones` submodules. Proposed next splits:

- `raycast_narrow_phase.rs`: `narrow_phase_accept`, triangle tests, inferred
  shapes and AABB helpers.
- `raycast_rays.rs`: cursor and parent-forward ray construction.
- Tests move beside their code.

Keep the hot paths direct (no trait objects); measure pointer and laser rays
with `CAT_PROFILE_SPATIAL` before and after.

## Validation

- `raycast_zones.rs` tests: analytic shapes (entry, exit from inside, misses)
  and a scaled zone hit without any renderable.
- `cargo test --release --lib` with the same failure set; interceptor and Sakura
  pistol hits, shield blocks and weapon grabs still work in play.
- Interceptor profile: `command_reuse_blocked_sorted_transparency` 0, fewer
  draws and visual instances.

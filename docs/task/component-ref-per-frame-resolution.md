# Task: stop resolving `ComponentRef` queries every frame

## Status

Proposed, not implemented. Found 2026-11-29 in the interceptor CPU profile.

## Problem

A `ComponentRef::Query` is meant to be resolved once and the `ComponentId`
cached (`component/component_ref.rs` module docs). In the 2-NPC interceptor
perf profile (GTX 1080, whole run including load), the world query evaluator
takes about 17% of self time: `evaluator::collect` 8.3%,
`matches_compound` 3.5%, `WorldQueryAdapter::matches_attribute` 2.7%, and
SipHash for name lookups 3.8%. Some of the 10% of malloc/free comes from it
as well. Each NPC adds a large skeleton subtree to every walk.

The evaluator itself is also wasteful (`crates/mittens-query/src/evaluator.rs`,
`World::run_query` in `ecs/mod.rs`):

- `find_component` collects every match in the subtree, then takes the first.
- `component_matches_selector(id, sel)` walks `id`'s whole subtree only to ask
  whether `id` itself matches. `resolve_world_root_query` (the `>` form)
  calls it for every world root, and `world_roots()` scans every component.
- `WorldQueryAdapter::children_of` allocates a `Vec` for each visited node.
- The selector is re-parsed on every call.

## Per-frame call sites (audit 2026-11-29)

Paths relative to `src/engine/ecs/`.

| Site | What runs each frame | Fix |
|---|---|---|
| `system/humanoid_bone_map_system.rs` `first_skinned_gltf_below` via `request_for_avc` | `find_all_components(avc, "GLTF")` over the whole avatar, 3–5 times per avatar per frame (avatar_control `mod.rs`, `topology.rs`, `eyes.rs`, `eye_blink.rs`, `mouth.rs`) | Cache avatar → GLTF on `query_revision` |
| `system/static_contact_system.rs` `movement_target` | `movement_target_source` is resolved before `movement_target_id` is checked, per mover per tick; also from `zone_observation_system.rs` | Cache on `query_revision` |
| `system/static_contact_system.rs` `home_spaces` | exclude ref (ParentScope), per mover per tick | `query_revision` |
| `system/zone_query.rs` `resolve_zone_frame` | `frame_source` with no resolved field; callers in static_contact, zone_observation, world_raycast, projectile_motion, avatar capsule, zone_visualization | `query_revision` |
| `system/secondary_motion_system.rs` `chain_contacts` → `armature_scope.rs` `joint_root` | per chain per tick, plus per surface candidate (Armature owners) | Store the root on `BoundChain` at bind time |
| `system/attachment_system.rs` `auto_mount` | `movement_root` and `auto_mount_zone` for each free rider × seat | `query_revision` |
| `system/amplitude_system.rs` `refresh_consumers` | `VolumeNormalization.source`; `Amplitude` re-queries while unresolved | `query_revision`, cache misses |
| `system/grid_system.rs` `sync_paint_raycast_targets` | `find_component(owner, "#grid_live_raycastable")` per grid | Store ids in `GridEntry` |
| `system/transform_system.rs`, `system/attachment_system.rs` → `component/transform_operator.rs` `resolve_target_component` | up to 2 WorldRoot queries per changed-transform propagation | Reuse `TransformOperatorSystem::parent_targets` (already keyed on `transform_dependency_revision`) |
| `system/transform_operator.rs` inverse-local `resolve_source_component` | every evaluation | `query_revision` |
| `system/input_system.rs` `translation_basis_source` | while moving or dragging | `query_revision` |

Repeat each frame only while unresolved (need a negative cache): `ik_system.rs`
(gated on `is_null()`), `avatar_control_system/mouth.rs`,
`avatar_control_system/capsule.rs` (before the capsule exists),
`pointer_system.rs` → `rest_attachment.rs` (until the hand mount exists, and
on error).

Already fine: `swept_zone_events`, `ik/lower_body/support.rs` and the
`secondary_motion_system` collision refresh are revision-gated; bindings,
sliders, selection, grabs, drags, and scripting `query`/`query_all` run on
events or explicit calls.

## Invalidation key

`World::query_revision` is bumped in `get_component_record_mut` and
`remove_component_leaf`: every add, attach, detach, `set_parent`, rename and
remove. The query adapter only matches on name, type, guid and children, all
of which change only through the record, and typed component writes do not
bump it. It is a correct, conservative key.

## Rule

Every query resolution caches its result, found **or not found**, until
`query_revision` changes. A reference that doesn't resolve is checked again
only after the world's topology or names change, never every frame.

## Ownership

The system that owns the component holding the reference owns the cache.
Nothing central on `World` holds resolved ids.

| Cache | Owner |
|---|---|
| Avatar → skinned GLTF (all `request_for_avc` callers: `mod.rs`, `topology.rs`, `eyes.rs`, `eye_blink.rs`, `mouth.rs`, `detail_collision.rs`) | `avatar_control_system`, in its per-avatar runtime state; sub-steps take the stored id. `HumanoidBoneMapSystem` keeps only its per-GLTF reports |
| Mouth, capsule ids (already cached on found) | `avatar_control_system`; add the miss case |
| `movement_target_source`, home-space exclude | static contact system |
| `ZoneComponent.frame_source` | zone code, shared by contacts, zone observation, raycast, projectiles and the avatar capsule |
| `VolumeNormalization.source`, `Amplitude` source | amplitude system |
| Grid raycast targets | grid system (`GridEntry`) |
| Transform-operator parent and inverse-local sources | transform operator system (`parent_targets`) |
| Chain joint root | secondary motion (`BoundChain`, at bind time) |
| Auto-mount refs | attachment system |
| IK target / end effector (gated on `is_null()`) | IK system; add the miss case |
| Hand rest mount (`pointer_system` → `rest_attachment`) | pointer system; add the miss and error cases |

## Approach

1. A shared helper, e.g.
   `resolve_cached(world, &ref, owner, mode, &mut CachedRef { revision, id })`,
   that returns the cached `Option<ComponentId>`, a miss included, while
   `revision == world.query_revision()`. `Guid` skips the cache (already
   O(1)). Each owner from the table above holds its own `CachedRef`s.
2. Convert the sites above, starting with avatar control.
3. Evaluator: early exit for `find_component` (first DFS match per selector
   group, same result), root-only evaluation for
   `component_matches_selector`, visit children by slice instead of
   allocating, and cache parsed selectors.

## Validation

- Interceptor 0 vs 2 NPC CPU run (`tests/profile-interceptor-cpu.sh`, with
  `PERF=1`): `evaluator::collect` should drop out of the top of
  `tests/perf-flat.py`, and update ms per NPC should fall.
- Existing ECS, contact, IK, attachment and avatar tests pass. Add a test
  that a cached ref re-resolves after rename, reparent and remove, and that
  an unresolved ref is not queried again until `query_revision` changes and
  resolves once its target is added.

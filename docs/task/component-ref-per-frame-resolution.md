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

## Per-frame call sites (audit 2026-11-29)

Paths relative to `src/engine/ecs/`.

| Site | What runs each frame | Fix |
|---|---|---|
| `system/humanoid_bone_map_system.rs` `first_skinned_gltf_below` via `request_for_avc` | `find_all_components(avc, "GLTF")` over the whole avatar, 3–5 times per avatar per frame (avatar_control `mod.rs`, `topology.rs`, `eyes.rs`, `eye_blink.rs`, `mouth.rs`) | Cache avatar → GLTF on the avatar's subtree revision |
| `system/static_contact_system.rs` `movement_target` | `movement_target_source` is resolved before `movement_target_id` is checked, per mover per tick; also from `zone_observation_system.rs` | Cache on the subtree revision |
| `system/static_contact_system.rs` `home_spaces` | exclude ref (ParentScope), per mover per tick | subtree revision |
| `system/zone_query.rs` `resolve_zone_frame` | `frame_source` with no resolved field; callers in static_contact, zone_observation, world_raycast, projectile_motion, avatar capsule, zone_visualization | subtree revision |
| `system/secondary_motion_system.rs` `chain_contacts` → `armature_scope.rs` `joint_root` | per chain per tick, plus per surface candidate (Armature owners) | Store the root on `BoundChain` at bind time |
| `system/attachment_system.rs` `auto_mount` | `movement_root` and `auto_mount_zone` for each free rider × seat | subtree revision |
| `system/amplitude_system.rs` `refresh_consumers` | `VolumeNormalization.source`; `Amplitude` re-queries while unresolved | subtree revision, cache misses |
| `system/grid_system.rs` `sync_paint_raycast_targets` | `find_component(owner, "#grid_live_raycastable")` per grid | Store ids in `GridEntry` |
| `system/transform_system.rs`, `system/attachment_system.rs` → `component/transform_operator.rs` `resolve_target_component` | up to 2 WorldRoot queries per changed-transform propagation | Reuse `TransformOperatorSystem::parent_targets` (already keyed on `transform_dependency_revision`) |
| `system/transform_operator.rs` inverse-local `resolve_source_component` | every evaluation | subtree revision |
| `system/input_system.rs` `translation_basis_source` | while moving or dragging | subtree revision |

Repeat each frame only while unresolved (need a negative cache): `ik_system.rs`
(gated on `is_null()`), `avatar_control_system/mouth.rs`,
`avatar_control_system/capsule.rs` (before the capsule exists),
`pointer_system.rs` → `rest_attachment.rs` (until the hand mount exists, and
on error).

Already fine: `swept_zone_events`, `ik/lower_body/support.rs` and the
`secondary_motion_system` collision refresh are revision-gated; bindings,
sliders, selection, grabs, drags, and scripting `query`/`query_all` run on
events or explicit calls.

## Invalidation key: a revision per subtree

`World::query_revision` (added 2026-10-12, `9a64f587`, for transform-operator
operand caching; now also read by attachment, avatar capsule, collidable BVH,
IK lower-body support, rigging and swept zone events) is one global counter.
It is bumped in `get_component_record_mut` and `remove_component_leaf`:
every add, attach, detach, `set_parent`, rename and remove anywhere. It is
correct (the query adapter only matches on name, type, guid and children)
but far too coarse: a rocket spawned anywhere invalidates every cached
reference in the world.

Replace it, for reference caching, with a revision per subtree:

- Each component record gets a `subtree_revision`. A record change bumps the
  changed node and every ancestor, O(depth). A reparent bumps the old and
  new ancestor chains; a removal bumps the old ancestors; multi-parent
  attachments (`additional_parents`) bump every parent chain.
- A `BoundRef` stores the revision of its **query root**: the owner for
  `SelfSubtree`, the scope node for `ParentScope`. Only a change under that
  root can change the answer, so changes elsewhere (rockets, effects, other
  NPCs) leave it cached.
- `WorldRoot` queries (`/…`, `>…`) still depend on everything and keep the
  global counter; there are few, and they are candidates for `Guid` or
  scoped refs.
- A `Missing` result needs the root to still exist; if the root itself is
  removed, the owner's ancestors are bumped anyway.
- The global `query_revision` stays for its current users until each is
  reviewed against the scoped form.

Before building it, count revision changes per frame in the CPU profile
(global and for the hottest roots, e.g. each NPC avatar) to confirm which
scripts or systems change topology every frame.

## Rule

Every query resolution caches its result, found **or not found**, until
its query root's subtree revision changes. A reference that doesn't resolve is checked again
only after the world's topology or names change, never every frame.

## Design: the reference carries its resolution

A component field that holds a reference stores its resolution state next to
the authored form, so failure is remembered where the reference lives:

```rust
pub struct BoundRef {
    pub source: ComponentRef,          // authored form, dumped verbatim
    state: Cell<Resolution>,           // runtime only
}

enum Resolution {
    Unresolved,                        // never tried, or retry requested
    Found { id: ComponentId, revision: u64 },
    Missing { revision: u64 },
}
```

- `resolve(world, owner, mode) -> Option<ComponentId>` returns the stored
  result while its query root's `subtree_revision` is unchanged (the global
  `query_revision` for `WorldRoot` queries); otherwise it queries
  again and stores `Found` or `Missing`. `Guid` sources resolve through the
  O(1) guid map each time (cheap) but still record `Missing`.
- `retry()` resets to `Unresolved`, for causes the revision doesn't capture
  (e.g. a script or loader knows a target is about to exist).
- A revision change is the general "reason to believe it could resolve now":
  it changes on every add, remove, attach, detach, reparent and rename, which
  is everything a selector can match on.
- `Found` is also checked for liveness (the id still has a record) before
  use; a removed target bumps the revision anyway.
- `PartialEq`, `Clone` (state reset to `Unresolved`) and dump only see
  `source`, so save → reload is unchanged.
- `Cell` works with `&World` resolvers. `World` is already `!Sync` (the
  selector parser is a `RefCell`), so this does not block anything that works
  today; parallel simulation over `&World` will need both made thread-safe.

This replaces the ad-hoc `*_source` + `*_id` field pairs (e.g.
`movement_target_source` / `movement_target_id`, IK `target_source` / target
id) with one `BoundRef`.

## Where each reference lives

| Reference | Field becomes `BoundRef` on |
|---|---|
| `movement_target_source`, home-space exclude | `CollidableComponent` |
| `frame_source` | `ZoneComponent` (shared by contacts, zone observation, raycast, projectiles, avatar capsule) |
| `VolumeNormalization.source`, `Amplitude` source | the amplitude components |
| Transform-operator parent and inverse-local sources | `TransformOperatorComponent` (retire or keep `parent_targets` as the reverse index) |
| IK target / end effector | `IKChainComponent` |
| Hand rest mount refs | the rest-attachment owner; also remember errors |
| Auto-mount refs | the attachment components |
| `joints` (joint tree root, resolved per chain per tick via `armature_scope::joint_root`) | `ArmatureComponent` |

Two per-frame lookups have no authored reference at all:

- Avatar → skinned GLTF for all `request_for_avc` callers (`mod.rs`,
  `topology.rs`, `eyes.rs`, `eye_blink.rs`, `mouth.rs`, `detail_collision.rs`)
  is found by convention ("first skinned GLTF below the AVC"). Give
  `AvatarControlComponent` an optional authored model `ComponentRef`, held as
  a `BoundRef` whose default source is that convention, so it caches the same
  way; sub-steps take the resolved id. `HumanoidBoneMapSystem` keeps only its
  per-GLTF reports.
- Grid raycast targets: the grid system spawns `#grid_live_raycastable` and
  `#grid_live_renderable` itself, then finds them by name each frame. Store
  the ids in `GridEntry` when it creates them; no query needed.

## Approach

1. Add `BoundRef` beside `ComponentRef` in `component/component_ref.rs`.
2. Convert avatar control's GLTF lookup first (largest per-NPC cost), then
   the fields above in table order.
3. Evaluator (done 2026-11-29): `find_component` uses
   `QueryEvaluator::first` (first DFS match per selector group, same
   result); `component_matches_selector` uses `matches_root` (only the
   component itself); children are visited by slice through
   `QueryTreeAdapter::visit_children`. Selectors were already cached by the
   MMQ parser.

## Progress

- 2026-11-29: evaluator changes above; the avatar → GLTF lookup is cached on
  `AvatarControlComponent::model_gltf_candidates` (GLTFs below the avatar,
  keyed on the global `query_revision`; the skinned check still runs per
  call because joint import doesn't bump the revision). The CPU profile
  counts world queries and `query_revision` changes per frame. Not yet
  built or measured.

## Validation

- Interceptor 0 vs 2 NPC CPU run (`tests/profile-interceptor-cpu.sh`, with
  `PERF=1`): `evaluator::collect` should drop out of the top of
  `tests/perf-flat.py`, and update ms per NPC should fall.
- Existing ECS, contact, IK, attachment and avatar tests pass. Add
  `BoundRef` tests: a found ref re-resolves after rename, reparent and remove, an
  unresolved ref is not queried again until its root's subtree changes (and
  not when an unrelated tree changes), and
  resolves once its target is added, `retry()` forces a query, and dump
  output is unchanged.

# Battle frame cost: whole-world rebuilds on every query revision

Date: 2026-12-16

Status: in progress. Capsule routing fixed (fd18890a, measured: 2.3 ms →
0.01 ms in battle); animation runtime leak fixed (69b12260); transform tree
patches per world root instead of rebuilding (measured: tree_rebuilds 0 in
battle). The ancestor indexes and CollidableBvh now follow the world's
topology log too (unbuilt): `World` keeps one ordered log of record changes
and removals that each cache reads from its own cursor
(`topology_changes_since`), and one contact-change set per collision index
(`contact_feed`) so the projectile index no longer takes the contact
index's changes. The ancestor indexes re-climb only the keys at or below a
changed node; CollidableBvh re-resolves the collidables below changed nodes
(plus named-frame zones) instead of all of them, and refreshes in full only
when the log or its feed outran it. A collidable whose frame only moved
(a transform write, no topology change) now follows it without being
re-resolved (`CollidableBvh::follow_pose`; `posed` in the contact profile).
Zone queries test cut meshes in the mesh's own space when its frame is
rigid with uniform scale (`TriangleMesh::translation_at`, `sweep_at`,
`contains_at`), so moving cut meshes no longer rebuild a world-space copy
per pose, and zone observation resolves each zone's shape and frame once
per tick instead of per test (unbuilt).

Related: [compact-transform-tree](compact-transform-tree.md),
[damage-impacts-without-ecs-churn](damage-impacts-without-ecs-churn.md),
[physics-step-and-zone-cost](physics-step-and-zone-cost.md),
[component-ref-per-frame-resolution](component-ref-per-frame-resolution.md),
[transform-change-fan-out](../bugs/transform-change-fan-out.md).

## Evidence

Radio morning recordings, Focus 3, physics at 120 Hz
(`benchmarks/perf-2026-12-16_*.mms`; spawn 04-42, security room 04-45 and
04-47, lower battle 04-49, upper battle 04-52):

| | spawn | battle (median) | battle (slow seconds) |
|---|---|---|---|
| fps | 42 | 27 | 16-25 |
| update_ms | 6.7 | 18-22 | 40+ |
| gpu_ms | 3.8 | 2.8-5.3 | under 9 |
| animation_signals | 0.13 | 2.0 | 4-5 |
| capsule_prepare | 0.07 | 2.0-2.3 | 4 |
| velocity_contacts | 1.1 | 2.5 | 3 |
| static_contact | 0.7 | 1.8 | 2.8 |
| zone_observation | 0.37 | 1.0-2.5 | 2.7 |

The battles step only about 5 bodies, 25 zone movers and 20 zone pairs, with
4-6 NPC avatars, but the scene has about 38,000 components. Costs follow the
scene's size, not the number of things moving.

## Shared cause

`World::query_revision` moves on every add, reparent, rename or removal
anywhere. In a battle every rocket, laser, explosion, hit number and sound
voice does that, several times a frame and between physics steps. These
caches treat any change as "everything changed" and rebuild over the whole
world:

- `TransformTree::current` (`transform_tree.rs`): a full rebuild, paid by the
  first transform write of the frame, usually a Keyframe `update_transform`
  in animation_signals. A Keyframe `remove_subtree` later in the same drain
  sends the rest of the writes down the stale-tree fallbacks (world walk,
  skinned subtree walk with hash lookups, light walk with `Vec::contains`).
- The skinned and light `AncestorIndex` rebuilds.
- `CollidableBvh` sync (`collidable_bvh.rs`): re-resolves every collidable
  (zone frame with a matrix inverse, suppression scans, home context walk,
  allocations), at the first contact tick after each change, including
  between physics steps.
- Capsule translation samples (`translation_sample_status`): every avatar's
  sample reads as Pending and is re-propagated through `transform_changed`.
- Before fd18890a, each avatar's movement target: a world-root selector
  search over every component, several times a frame.

## Proposal

Scope invalidation to what changed instead of the global revision:

1. Record dirty world-root segments (adds and removals already go into
   `contact_changes`; `set_parent`/`detach` should mark the moved subtree).
   Rebuild only those segments of `TransformTree` and the ancestor indexes;
   keep the full rebuild for unknown topology changes.
2. `CollidableBvh`: refresh only collidables in dirty segments, plus those
   that resolve through a `ComponentRef::Query` (kept as a set) when names or
   guids change.
3. Translation samples: on a revision-only change, keep the state if the
   source still resolves to the same id and is still an ancestor.
4. Cheaper alternative to churn at the source: pool effect trees (as
   `rocket_explosion.mms` and `explosion_sound.mms` already do) so firing
   doesn't add or remove components; see damage-impacts-without-ecs-churn.

Smaller items found alongside:

- `zone_observation`: moving cut meshes miss `TriangleMesh::world`'s
  one-frame cache and rebuild a world-space BVH per frame; test in the
  mesh's local space instead. Each pair also resolves the same zone frames
  5-7 times.
- Contact: per-mover `movement_target`, `resolve_zone_frame` and
  `home_spaces` lookups repeat every step; `step_carries` resolves selectors
  every step; `take_contact_changes` drops the set's capacity each frame.
- Signals: one `transform_changed` per `UpdateTransform` intent; collapse
  runs to the last write per target and batch them.

## Validation

- First confirm with `MITTENS_PROFILE=1 CAT_PROFILE_SPATIAL=1` in the
  battle: `[spatial-profile][contact]` full_refreshes and maintenance time,
  and `[Frame] zone pairs ... mesh rebuilds`. Expose `TreeRebuilds`,
  `IndexRebuilds` and the fallback counters (now test-only in
  `update_cpu_profile`) in the frame timings, so recordings show them.
- Re-record the two battles at the same spots; the five phases above should
  drop toward their spawn values with the same object counts.
- `cargo test --release --lib` with the same failure set as before.

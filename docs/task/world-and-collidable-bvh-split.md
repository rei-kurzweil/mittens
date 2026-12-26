# Split `ecs/mod.rs` (World) and `collidable_bvh.rs` by responsibility

Date: 2026-12-16

Status: proposed, not started.

Both files grew past 1,000 lines while change tracking moved into them
(topology log, contact feeds, incremental sync); see
[battle-cost-query-revision](battle-cost-query-revision.md).

## `src/engine/ecs/mod.rs` (about 1,280 lines)

`World` storage, graph edits (attach, detach, reparent, shared
attachments), per-type id indexes, change tracking and removal history are
one file. Proposed:

- `world_changes.rs`: `query_revision`, the topology log
  (`topology_cursor`, `topology_changes_since`), contact feeds
  (`contact_feed`, `take_contact_changes`), shading/material change sets.
- `world_graph.rs`: `add_child`, `set_parent`, `detach_*`,
  `parents_of`, attachments and their revision checks.
- `world_indexes.rs`: `track_component_dependencies` and the per-type id
  sets.
- `mod.rs` keeps `World`'s fields, storage access and removal.

Constraints: the change notes stay inline in the mutation paths (no
callbacks or dynamic dispatch); `note_contact_change` keeps taking the
field, so typed writes can call it while holding their component.

## `src/engine/ecs/system/collidable_bvh.rs` (about 1,140 lines)

Surface queries (sweeps, support, floor), the world index and its sync,
the per-context sets, and tests. Proposed:

- `collidable_surface.rs`: `Surface` and its query methods.
- `collidable_bvh.rs`: the index, `sync` and contexts.
- `collidable_bvh_tests.rs`: the tests.

Constraints: `Surface` stays a plain struct in a contiguous `Vec` the BVH
indexes; no per-query allocation.

## `src/engine/ecs/system/static_contact_system.rs` (about 1,110 lines)

The fast-move sweep already sits in `static_contact_sweep.rs`. Also proposed:

- `static_contact_spaces.rs`: `Space`, `home_spaces`, `add_overlays` and the
  outbound/rider bookkeeping.
- `static_contact_velocity.rs`: `resolve_contact_velocity` and
  `movement_target`.
- `static_contact_system.rs` keeps the pass and its profiling.

Constraints: the candidate buffers stay on the system and are reused; no
allocation per mover.

## Validation

`cargo test --release --lib` with the same failure set; the battle
recordings' `static_contact` and `velocity_contacts` unchanged by the move.

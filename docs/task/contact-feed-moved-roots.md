# Contact feed: note moved roots, not every node

Status: open, 2026-12-23. Found mapping transform changes
([transform fan-out map](transform-fan-out-map.md), hotspot 1;
`examples/transform-fan-out.mms`, "Feed roots, not nodes").

## Problem

`propagate_subtree` writes each node's world matrix through
`World::get_component_by_id_as_mut::<TransformComponent>`
(`system/transform_system.rs`, `visit_child`). That accessor notes the id in
every collision contact feed (`ecs/mod.rs`, `note_contact_change`; two feeds
in production: static contacts and projectiles). So a write notes every
transform below it, not the one that moved: every bone IK, secondary motion
or ragdoll writes, every frame, is a set insert per feed, and
`CollidableBvh::sync` then looks each one up. A feed whose reader syncs
rarely (projectiles) can reach its 65,536 cap and force a full collider
refresh.

## Proposal

- Propagation writes world matrices through an accessor that doesn't note
  contacts (the transform system owns world matrices; `set_cached_world`
  style), and `transform_changed` notes the moved root once.
- `CollidableBvh::sync` treats a noted root as "everything framed at or
  below it moved": it already keeps frame -> dependent collidables
  (`follow_pose`); it needs the collidables below a node, which the compact
  transform tree's ranges (or an ancestor index like the lights') can serve
  without a walk.
- Local writes that aren't propagation (a script setting a transform) keep
  noting their own id.

## Performance and validation

- Hot path: no new allocation per write; one feed insert per moved root.
- Tests: a collider under a moved root follows it (static and projectile
  indexes); a bone write under a skinned avatar adds one feed entry, not one
  per bone below; the feed never overflows in a 10-minute NPC run.
- Measure: interceptor 2-NPC profile and
  `tests/moving_raycast_refit_profile.rs` (frame ms), before and after.

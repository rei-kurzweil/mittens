# Redundant transform writes

Status: open, 2026-12-23. Small fixes found mapping transform changes
([transform fan-out map](transform-fan-out-map.md), hotspots 3, 6, 7, 8;
`examples/transform-fan-out.mms`, gold cards).

Each is a separate small change; each costs a full transform fan-out
(propagation, lights, skinning marks, raycast queue, contact feed) where
nothing new happened, or misleads readers of the frame order.

## 1. View follow writes every follower every frame

`view_follow.tick` (`system/view_follow_system.rs`) sends an
`UpdateTransform` for every follower every frame, moved or not. Compare
with the last pose sent (or the source's world matrix since last frame) and
skip when unchanged.

## 2. Velocity writes each body twice

`velocity_system.rs` writes the TransformComponent directly and then pushes
an `UpdateTransform` intent with the same values, applied matrices-only at
the substep flush (and through `update_transform`'s transition check). Keep
one path: the direct write plus the batch, as the carry and contacts do.

## 3. The raycast index flushes twice a frame

`bvh.tick` runs at update lines 257 and 406; IK, ragdoll, secondary motion,
layout, view follow and scripts write after the second, so pointer rays see
their moves next frame. Flush lazily before a frame's first ray instead
(and keep the late flush for queries after IK), or move the second flush
after the avatar phase.

## 4. `TransformSystem::tick` does nothing

It's called twice a frame (update lines 242 and 611) with comments implying
it propagates; propagation happens on every write. Remove the calls (or
make it do the batched propagation the compact tree plans) and fix the
comments.

## Validation

Existing tests for view follow, velocity integration and pointer rays; the
`[raycast-refit]` profile and the interceptor profile for frame time.

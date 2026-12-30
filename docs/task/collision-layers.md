# Collision layers

Date: 2026-12-02

Status: proposed (not started). For review.

## First slice: collider roles (2026-12-03, unbuilt)

Not layers yet, but the "step on versus stopped by" split for stairs:
`Collidable.movement_only()` and `.support_only()` (`CollidableRole`, default
both). `CollidableBvh::query` (movement, zone sweeps, projectiles, collision
contexts) leaves out support-only surfaces; `query_support` (the leg IK's
foot support) leaves out movement-only ones. A stair's five fine rises per
step, there so the round capsule glides up, are movement-only; its drawn
treads are support-only boxes, so feet land on the steps you see instead of
up to four fifths of a rise below them. Applied to `ship_stairs`, the Subway
stairwell and security stairs, and `low_rise_building`. Tested in
`collidable_bvh` (movement_queries_skip_support_only...).

`.hit_only()` (2026-12-30, unbuilt) is the third role: shots and zone sweeps
meet it, contacts don't. `player_hitbox` uses it. As an ordinary read-only
collider a passenger's hitbox was an obstacle inside the pickup's own slide
spheres: the truck shook with a peer in the cab and was launched, rider and
all, when they stood in the bed. The avatars' leg spheres still block other
avatars.

## Why

Collision contexts say *where* colliders live and who queries them (a
vehicle's interior, an overlay near a moving train). Nothing says *who
collides with whom* inside a space: an obstacle blocks every mover near it.
Cases that need that:

- The Subway Station train: a shell that stops pickups but lets players
  walk through (or at least board freely). Today the only options are a
  shell with doorway gaps that also blocks players, or none.
- Stairs: the capsule rides fine ramp sub-boxes, but feet should land on
  the drawn treads ("body-only" ramp boxes, "feet-only" tread boxes); today
  the walking IK's foothold search sees the ramp boxes, so feet sink into
  the front of each drawn step.
- Sensors that should only report some movers (the train's strike zone
  only cares about vehicles; scripts filter by `truck_index`).

## Proposal

```mms
// What a mover is (one layer).
Collidable.slide().layer("vehicle")          // pickups' movement zones
// avatars' capsules default to "player"

// Whom a blocker blocks (default: every layer).
Collidable.obstacle().blocks(["vehicle"])    // the train's shell
Collidable.static().blocks(["player"])       // body-only stair ramp boxes

// Whom a sensor reports (default: every layer).
Zone.cube(...).enable_events().reports(["vehicle"])
```

Foot placement (the walking IK's support query) gets its own layer,
"feet": a surface whose `blocks` leaves out "feet" isn't a foothold. Stair
treads for feet only: `Collidable.static().blocks(["feet"])`.

## Engine

- Layer names map to bits of a `u32` mask, assigned on first use; a
  collider resolves its names once when created or edited, not per query.
- `CollidableComponent` gains `layer: u32` (movers; default by kind) and
  `blocks: u32` (static, obstacle; default all bits). Sensors gain a
  `reports` mask on the zone's observation.
- The retained contact BVH stores each surface's `blocks` mask; mover vs
  surface tests add one `blocks & layer != 0` check before the shape test.
  No rebuilds, no per-query allocation; overlay contexts and the world tree
  keep their fast paths.
- `SupportQuery` (lower body) skips surfaces without the "feet" bit.
- Zone observation skips movers whose layer isn't in the sensor's
  `reports`.

## Scope

v1: movers (slide), static and obstacle colliders, sensors, foot support.
Not in v1: other physics bodies, per-context default masks, changing layer
names at runtime.

## Validation

- Unit: a mover passes a surface that doesn't block its layer and is
  stopped by one that does, in the world tree and in an overlay context.
- Unit: support query ignores a non-foothold surface.
- Unit: a sensor with `reports(["vehicle"])` doesn't report a player.
- Subway Station: a train shell blocking only vehicles; stairs with
  body-only ramps and feet-only treads; measure frame time before/after
  (the mask check should be noise).

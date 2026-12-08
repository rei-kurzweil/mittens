# Multiplayer motion blending

Date: 2026-12-07

Status: proposed; nothing implemented. Replaces the interpolation buffer
planned as [roadmap](multiplayer-roadmap.md) follow-up 1 and
[full-body tracking](multiplayer-full-body-tracking.md) slice 4.

A live diagram of the approach, comparing it with today's behaviour and
with velocity-only extrapolation:
[examples/fountain-night-motion-blending.mms](../../examples/fountain-night-motion-blending.mms)
(XR; scripted, not networked).

## Problem

As a client, the Subway Station feels like 20 fps whatever the frame rate.
Things the host simulates are applied as they arrive, with nothing between
updates:

- Raiders (`network/npc_replication.mms`) send one scripted record at 20 Hz;
  the client sets the puppet's root, head and hands with `world_trs()` /
  `trs()` on each one, so they move in 20 Hz steps.
- Pickups (`network/pickup_replication.mms`) are applied the same way (to
  confirm while implementing).
- The other player's root, head and hands use bound transform channels
  (`bind_transform`), applied as received. Bound publications send whenever
  the transform changes, so these probably arrive near the host's frame
  rate; uneven arrival still shows.
- The train (`trains/subway_loop_train.mms`) keeps moving at its last speed
  between 10 Hz samples and jumps on each one.

`multiplayer_system.rs` lists snapshot interpolation as deliberately absent.

Not yet ruled out: a client-only frame-time cost. Before relying on this
ticket's fix, check the client's FPS readout, and whether its own view is
smooth with nothing host-driven in sight. If the readout itself is near
20, profile the client's replication handlers first.

## Approach: projective velocity blending

The client keeps moving each remote object on its own and absorbs each
correction into that motion instead of snapping to it.

On each correction (position p, velocity v, acceleration a, rotation q,
angular velocity w, as the host had them):

1. Predict where the host's object will be after the blend time T:
   `target = p + v·T + ½·a·T²`, and the rotation `q` turned by `w·T`.
2. Set the shown pose's blend velocity to `(target − shown) / T`, and its
   blend angular velocity to the turn from the shown rotation to the
   predicted one over T.
3. Each frame, move the shown pose along those velocities.

The next correction usually lands about when T runs out and replaces them.
This handles acceleration: speeding up leads with the acceleration instead
of falling behind, and a stopping object eases onto where the host stopped
it, without overshooting and snapping back.

- **Snap:** past an error of `snap` metres (respawns, seats, teleports),
  jump to the corrected pose and continue from there.
- **Settle:** with no correction for `settle` seconds, ease the blend
  velocities to zero instead of drifting on.
- **Missing velocity:** a correction without velocity or acceleration gets
  them estimated from the last two corrections, so plain transform records
  still blend.
- **Space:** world, or local to the target's parent (heads and hands under a
  root).

Not in scope: rendering in the past with a snapshot buffer, compensating
for latency (adding velocity × one-way latency), and lag compensation for
hits. Hits are judged against the blended pose a client sees; that matches
today's behaviour, except that the pose is now between updates.

## Engine: `MultiplayerBlendingSystem`

A new ECS system (`src/engine/ecs/system/multiplayer_blending_system.rs`)
with two components. All the maths and all per-frame work is Rust; MMS only
configures components and passes corrections along.

### `MotionBlend` (receiving side)

Attached under the transform it drives. Holds the shown pose, the blend
velocities, the pending correction (if any), time since the last correction,
and the previous correction (for estimating velocity).

Per frame, for each enabled blend: apply a pending correction (the steps
above), integrate the shown pose, check settle, and write the parent
transform in its space. A few vector and quaternion operations per blend,
no allocation, nothing when no blends exist.

While enabled, a blend owns its target's transform. Another writer on the
same target (an AVC root, a `Velocity`, a bound channel without a blend) is
a setup error, reported once, not a silent fight.

### `MotionProbe` (sending side)

Attached under any transform on the sender. Each frame it differences that
transform against last frame (world, or local to the parent) and keeps
linear velocity, acceleration and angular velocity, smoothed over a few
frames so a single uneven frame doesn't spike the acceleration. Needed
because most of what we send (a VR head, hands, an animated raider root)
moves by having its transform set, not through a `Velocity`.

### Bound channels

- A subscription's `bind_transform(target, ...)` whose target has a
  `MotionBlend` hands each sample to the blend instead of writing the
  transform (no script per sample).
- A publication's `bind_transform(target, ...)` whose target has a
  `MotionProbe`, on a channel of the motion record type, fills the velocity
  fields from the probe.
- Plain `bind_transform` without either component is unchanged.

## MMS API (draft)

```mms
// The motion record: an ordinary typed-channel schema.
let motion_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3,
    linear: vec3, acceleration: vec3, angular: vec3 }

// Receiving: under the transform it drives.
let blend = MotionBlend.over(0.075).snap(2.0).settle(0.15).space("world") { name = "raider_root_blend" }
puppet.root.attach(blend)
// From a scripted record; velocity fields optional.
blend.correct({ translation = s.root_pos rotation_quat_xyzw = s.root_rot
    linear = s.root_vel acceleration = s.root_acc angular = s.root_spin })
blend.snap_to({ translation = spawn rotation_quat_xyzw = q })
blend.set_enabled(false)    // back to local control
blend.error()               // metres from the last correction's prediction, for diagnostics

// Or bound, with no script per sample:
socket.subscribe("root").from(address).type(motion_type).bind_transform(remote.root, { space = "world" })

// Sending: under the transform it measures.
let probe = MotionProbe.space("world") { name = "raider_root_probe" }
npc.root.attach(probe)
sample.root_vel = probe.linear()
sample.root_acc = probe.acceleration()
sample.root_spin = probe.angular()
```

`correct()` only stores the pending correction; the system does the maths
on its next pass. For raiders and trucks it replaces the `world_trs()` /
`trs()` calls the scripts make now, so it adds no script work.

Later, if many NPCs make the per-object `correct()` calls matter, a
scripted record's fields could bind straight to blends (for example
`channel.bind_motion({ root = blend_a, head = blend_b })`). Not in the
first version.

## Slices

1. **System and components with Rust tests.** `MotionBlend`, `MotionProbe`,
   `MultiplayerBlendingSystem`, script bindings (`correct`, `snap_to`,
   `set_enabled`, `error`, probe getters). Tests: a blend fed corrections
   along a constant-velocity path tracks it with no steps; along an
   accelerating path, its error stays small; a stop eases in without
   overshoot; a jump past `snap` snaps; with corrections stopped, it
   settles; local space under a moving parent; a probe on a moving
   transform reports its velocity, acceleration and spin.
2. **Raiders.** `npc_replication.mms`: the host probes the root, head and
   hands and sends their motion; the client's puppets get blends and
   `correct()` instead of `world_trs()` / `trs()`. Puppets keep physics off.
3. **Pickups and the attack drone.** Same in `pickup_replication.mms`; check
   wheels and other local animation read the blended motion.
4. **The other player.** `peer_players.mms`: root, head and hand channels
   switch to `motion_type`, with probes on the sender and blends on the
   receiver.
5. **Bound-channel path** (if not done in slice 4): subscriptions feed blends
   and publications fill from probes natively.
6. **Train** (optional): replace its own speed-carrying with a blend.

## Performance constraints

- Per-frame work only in Rust: one pass over blends, one over probes; no
  allocation, no script calls, nothing when none exist.
- Script work only per correction (20 Hz per object), replacing what the
  scripts do now.
- Bound channels add no script work.
- Measure with Profile marks or frame timings: client frame time with the
  Subway Station's raiders, before and after slice 2.

## Validation

- Slice 1's Rust tests.
- On the GTX 1080 / Focus 3 pair, as a client: raiders, trucks and the other
  player move smoothly at the client's frame rate; starts, stops and turns
  don't pop; respawns snap cleanly; a paused host's objects settle.
- `blend.error()` logged for one raider while tuning `over`, `snap` and
  `settle`.

## Open questions

- Component names: `MotionBlend` / `MotionProbe`, or network-flavoured
  (`NetBlend`, `RemoteMotion`).
- Default blend time: one send interval (most responsive), or about 1.5–2
  (smoother, absorbs a lost packet). Start at 1.5.
- Whether heads and hands need blending at all once roots do (try roots
  first in slice 2).

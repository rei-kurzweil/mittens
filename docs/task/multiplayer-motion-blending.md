# Multiplayer motion blending

Date: 2026-12-07

Status: slice 1 written (system, components, script bindings, tests;
unbuilt where it was written, so build and run the tests first); slices 3
(pickups; not the attack drone) and 4 (the other player) written in the
scripts, unbuilt; slices 2, 5 and 6 to do. Replaces the interpolation buffer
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

### Registration: ids, never tree walks

The system never searches the tree to find its components. As in
`XREyeTrackingSystem`, `SystemWorld` calls the system's
`register_component(world, id)` when a `MotionBlend` or `MotionProbe` is
added and `component_removed(id)` when one is removed; the system keeps
them in id sets (`blends`, `probes`; dense, iterated in a stable order).

Each registered component resolves its target once: the parent transform's
`ComponentId`, cached on the component (like `AnimationComponent`'s
`resolved_scope`). Each pass compares the component's parent (one slot-map
read) with the cached id and resolves again only on reparent or when it is
gone; a new target starts from wherever that transform is.

Another writer is noticed without knowing who it is: each pass compares the
target's pose with the pose the blend wrote last frame (1 mm, or a tiny
turn), reports a difference once, and writes its own pose over it. A
world-space blend therefore expects its target's parent to stay put (roots
of remote players, raiders, trucks and the train are under the scene);
heads and hands under a moving root use local space.

The per-frame passes iterate the id sets and read and write through slot-map
ids: no tree traversal, no lookup by name, nothing when the sets are empty.

### `MotionBlend` (receiving side)

Attached directly under the transform it drives, one per transform; the
blend owns that transform while enabled. Holds the cached target id, the
shown pose, the blend velocities, the pending correction (if any), time
since the last correction, and the previous correction (for estimating
velocity).

Where blends go (on the client's copies only; the host's real objects get
probes, if anything):

| Replicated thing | Blend under | Space |
|---|---|---|
| Raider puppet | its root | world |
| Raider head and hands (if needed) | each of them | local to the root |
| Pickups, the attack drone | their root | world |
| The other player | root; head and hands | world; local to the root |
| Train | its root | world |

Children (meshes, wheels, limbs) follow the blended root for free.

How it is driven: network updates go to the blend, never to the transform.
A script's receive handler calls `blend.correct(...)` where it calls
`update_transform()` / `world_trs()` now; a bound channel hands each sample
to the blend's id natively. `correct()` only stores the pending correction.
Per frame, for each enabled blend: apply a pending correction (the steps
above), integrate the shown pose, check settle, and write the target
transform in its space through the normal transform update path, so
children, physics and rendering see an ordinary transform change. A few
vector and quaternion operations per blend, no allocation.

The blend drives position and orientation. World-space writes retain each
local scale axis when the conversion differs only by rounding. Feeding those
errors back each frame can invalidate uniform-scale avatar IK during yaw.

Other access:

- Reading the transform (`world_trs()`, raycasts, hits) gives the blended
  pose.
- Deliberate jumps (respawns, seats, teleports) use `blend.snap_to(...)`.
- `blend.set_enabled(false)` hands the transform back to local code; on
  re-enable it starts from wherever the transform is.
- Contacts never move a body with an enabled blend: its owner's machine
  resolves them (static_contact_system.rs). It is still an obstacle to others.
- Another writer on an enabled blend's target (an AVC root, a `Velocity`, a
  bound channel without the blend, a stray `update_transform()`) is a setup
  error, reported once; the blend overwrites it on its next pass rather than
  silently fighting, and doesn't treat it as an implicit snap (that would
  hide bugs).

### `MotionProbe` (sending side)

Attached under any transform on the sender, registered and resolved the
same way as a blend. Each frame it differences that
transform against last frame (world, or local to the parent) and keeps
linear velocity, acceleration and angular velocity, smoothed over a few
frames so a single uneven frame doesn't spike the acceleration. A jump of
over 1 m at over 100 m/s reads as a teleport: no motion. Needed
because most of what we send (a VR head, hands, an animated raider root)
moves by having its transform set, not through a `Velocity`.

### Riders on a vehicle

A rider's world pose is out of date by the time it's shown: at 15 m/s, a
50 ms send interval is 0.75 m of truck. So a pose sent from a vehicle is
relative to it. `Mountable.shared(id)` names a vehicle to both peers (trucks
with a socket, by their vehicle id; named subway cars). A
`MotionProbe.space("carrier")` measures relative to the shared vehicle its
target rides (seated, carried or attached), and `correct({ ... carrier })`
blends in that vehicle's space. Such blends run after the others are applied,
as the vehicle may itself be blended. Boarding and stepping off convert the
shown pose, so it doesn't jump. `peer_players.mms` sends the root this way
with `blend_root`, except that a pose carries only a ride number: `peer_rides.mms`
announces each ride's vehicle and seat once, reliably, and poses of a ride not
announced yet are dropped. Raiders' and loose items' poses are still in world space.

### Bound channels

- A subscription's `bind_transform(target, ...)` whose target has a
  `MotionBlend` hands each sample to the blend instead of writing the
  transform (no script per sample). The blend's id is resolved once, when
  the binding is made (or when a blend is later added under the target),
  and stored in the binding beside the target id.
- A publication's `bind_transform(target, ...)` whose target has a
  `MotionProbe`, on a channel of the motion record type, fills the velocity
  fields from the probe, through the probe id stored in the binding.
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

### Frame order

In `system_world_update.rs`, after physics: probes measure
(`tick_probes`), then the multiplayer session and UDP channels send and
receive, then blends apply what has arrived and write their transforms
(`tick_blends`, flushed at once), ahead of cameras, XR and avatar solving.

## Slices

1. **System and components with Rust tests** (written:
   `component/motion_blend.rs`, `system/multiplayer_blending_system.rs` and
   its `_tests.rs`, `scripting/registries/motion_blend_registry.rs` and
   `motion_blend_runtime_config.rs`; the `RegisterMotionBlending` intent). `MotionBlend`, `MotionProbe`,
   `MultiplayerBlendingSystem`, script bindings (`correct`, `snap_to`,
   `set_enabled`, `error`, probe getters), registration from `SystemWorld`
   on add and remove. Tests: adding and removing blends and probes updates
   the system's id sets; reparenting a blend re-resolves its target; a
   second writer on a blended target is reported once; a blend fed corrections
   along a constant-velocity path tracks it with no steps; along an
   accelerating path, its error stays small; a stop eases in without
   overshoot; a jump past `snap` snaps; with corrections stopped, it
   settles; local space under a moving parent; a probe on a moving
   transform reports its velocity, acceleration and spin.
2. **Raiders.** `npc_replication.mms`: the host probes the root, head and
   hands and sends their motion; the client's puppets get blends and
   `correct()` instead of `world_trs()` / `trs()`. Puppets keep physics off.
3. **Pickups and the attack drone.** Same in `pickup_replication.mms`; check
   wheels and other local animation read the blended motion. (Pickups done:
   `pickup_truck.mms` has the probe and blend; the blend is on only while the
   peer drives.)
4. **The other player.** `peer_players.mms`: root, head and hand channels
   switch to `motion_type`, with probes on the sender and blends on the
   receiver. (Done; the head and hands send only their mean speed since the
   last send, as a desktop hand's pose isn't a transform to probe. Held items
   hang on the peer's copy of the hand, `shared_grabbable.mms`, so they need
   no blend. A dead player's blends pause while `peer_ragdoll.mms` lets
   their copy fall.)
5. **Bound-channel path** (if not done in slice 4): subscriptions feed blends
   and publications fill from probes natively.
6. **Train.** `trains/subway_loop_train.mms`: its root gets a blend fed by
   the 10 Hz samples, replacing the script's own keep-moving-at-the-last-speed
   between samples.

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

### Peer rig boundaries

Keep rig creation and pose convention together when separating pose
channels from face and hand replication in `peer_players.mms`. Reuse the
existing rig driver after an avatar swap and send the head convention at
the existing periodic state cadence. Extract peer pose regression
fixtures from `multiplayer_tests.rs` where useful. Verify raw and blended
movement, mixed view modes, and avatar replacement. Compare packets and
avatar phase time at the same update rate.

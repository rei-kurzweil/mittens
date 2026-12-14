# Avatar torso tilt

A torso tilt channel for every avatar (players and NPCs), in vertical
posture: the torso leans by pitch (forward/back) and roll (left/right) on
top of the posture the body solver decides, from several causes at once.

## Why

Nothing imposes an upper-body posture today. The body solver
(`src/engine/ecs/system/ik/body/mod.rs`) decides torso pitch from tracking
alone (vertical, or horizontal on hands and knees, signalled as
`PostureChanged`), and the upper body solver (`ik/upper_body/`) is the only
writer of the torso bones, from that pitch. So the torso stays rigid while
flying, and hits or thefts get no physical reaction.

## Causes

- **Flying:** the torso leans with the flight, on top of the legs and hips'
  pivot (which already looks right; the torso is just rigid). Mostly roll
  into a strafe (left/right), less pitch with forward or backward flight.
- **Hits:** getting shot tilts the player or any NPC back, settling in 300
  to 900 ms (a stronger hit further and longer), mostly pitch back, some
  roll when hit from the side. NPCs get every hit in
  `npc_mitten/health.mms` (pistol, plasma, rocket blast); players in
  `shared_player_health`.
- **Steals:** a stagger, forward when an item is pulled toward an NPC,
  backward when pushed (docs/task/mitten-npc-steal-and-loot.md).
- Later: blasts, recoil, carrying something heavy.

## Channel: `ik/body/tilt.rs`

Per avatar, vertical posture only:

- a **spring** for pitch and roll (critically damped: it settles without
  bouncing) whose rest is the **held tilt**: `avatar.set_tilt(pitch, roll)`
  for lasting causes, 0 by default. It ramps: a new held tilt (strafing
  starts, 15 degrees of roll) is eased into over about 0.4 s and eased
  back out on stopping, never snapped. This is one angle pair per avatar
  feeding the IK, not spring bones: the secondary motion system's spring
  bones jiggle individual bones on the mesh (and pause while hidden),
  which would make the lean floppy and couldn't keep the head level;
- **impulses**: `avatar.tilt_impulse(pitch, roll)` kicks it from any cause;
  several add up, and it settles back on its own, so callers never animate
  it or clean up. A hit's strength sets the kick, so a stronger hit tips
  further and takes longer to settle (300 to 900 ms);
- **flight** sets the held tilt natively from the flight velocity in the
  avatar's frame while flying (`input_xr_flying`), back to 0 on landing, so
  nothing ticks in script;
- the body solver adds the spring's pitch to the pitch it decided (and its
  roll about the spine) before the upper body solver writes the bones; the
  body mode never changes;
- bounded: roll at most 15 degrees, pitch about 25; a spring ticks only
  while away from rest, so idle avatars cost nothing.

One spring carries every cause at once: a hit while strafing leans and
tips back together.

## Body and head

The tilt moves the body, not the head, except for roll:

- **Pitch (forward/back) is body only.** The torso (and, in flight, the
  legs through the hips' existing pivot) tilts; the head and the view
  don't pitch. The neck takes up the difference, so the head stays where
  tracking puts it, level as before.
- **Roll (left/right) carries the head too.** Side-stepping in the air
  rolls the torso and the head a little together, and the view with them
  (less than the torso). Roll is capped at 15 degrees.

So a hit (mostly pitch back) or a steal (pitch forward or back) bends the
body while the head and view stay put, and forward or backward flight only
moves the torso and legs. Strafing in the air is the one case the head and
view lean.

## View (camera layer)

The headset view follows the **roll only** (see Body and head): a
transform layered between the camera anchor (`rooftop_player`'s `camera`,
under the tracked head) and the cameras (CXR / C3D), at identity except
while rolled, turned by a share of the roll about the hips, over the VR
tracking and the gamepad's movement and turning, never replacing them.
Pitch never reaches the view. The engine writes the layer from the
channel's current roll each frame while away from rest, so view and body
stay in step with no script.

To check first: the XR eye views follow the CXR's world transform (so the
layer moves the view). If the renderer applies the HMD pose to the camera
directly, the layer goes in the engine's XR view composition instead.
Keep it small in VR (comfort).

## Slices, boundaries and what each touches

The channel is engine-side (IK); its causes stay with whatever owns them
(flight in the XR input, hits in the health scripts, steals in the NPC
scripts). Nothing outside `ik/body/` writes torso bones, and the channel
never changes the body mode.

### T1. Channel and hits

- New `src/engine/ecs/system/ik/body/tilt.rs`: per-avatar spring (pitch,
  roll), held tilt, impulses, ticked only away from rest.
- `ik/body/mod.rs` (471 lines): adds the spring's pitch to its decided
  `pitch` in vertical mode and hands roll to the upper body; owns the tilt
  map beside its avatars.
- `ik/upper_body/` (`mod.rs`, `rig.rs`): applies roll about the spine
  alongside the pitch it already writes. The tilt's pitch is body only:
  the neck/head solve (`ik/head_neck_body_constraint.rs`) keeps the head
  on its tracked pose and level, taking the torso's extra pitch in the
  neck; the tilt's roll is let through to the head (a share of it).
- Script surface: `avatar.tilt_impulse(pitch, roll)` and
  `avatar.set_tilt(pitch, roll)` on AvatarControl: declarations in
  `src/scripting/runtime_config.rs`, dispatch in
  `src/scripting/component_method_registry.rs` (2227 lines: new code goes
  in its own module per docs/task/scripting-registry-module-boundaries.md,
  dispatched first, as room_methods.rs does).
- Hit callers (MMS only): `npc_mitten/health.mms` (pistol, plasma, blast
  hits) and `network/shared_player_health.mms` (the local player's hits),
  impulse scaled by damage.
- Tests: tilt.rs unit tests (settling time by strength, impulses add,
  bound, rest costs nothing); a body solver scene test (pitch adds in
  vertical, ignored in horizontal), next to body_solver_scene_tests.rs.
- Not in T1: flight, the view, steals.

### T2. Flight lean

- `src/engine/ecs/system/input_xr_flying.rs`: while flying, set the
  avatar's held tilt from its flight velocity in the avatar's frame:
  roll into strafes (torso and head, and the view a little), pitch fore
  and aft for the torso with the legs (their existing hip pivot), the
  head not pitching; back to 0 on landing.
- Depends on T1. No script changes; desktop flight (if any) the same way.

### T3. View (camera layer)

- First, find where the XR eye views come from (CXR world transform, or
  the HMD pose applied to the camera directly) in the XR camera / view
  code under `src/engine/graphics/` and the CameraXR component.
- `assets/components/characters/rooftop_player.mms`: a layer T between
  `camera` and the CXR / C3D, named so the engine finds it, or engine-side
  in the XR view composition if the HMD pose bypasses the scene graph.
- A native writer for the layer (in `ik/body/tilt.rs`'s tick or the camera
  system) that turns it by a share of the tilt's roll about the hips,
  only while rolled. Pitch never moves the view (hits and steals bend
  the body, the view stays put).
- Depends on T1.

## Validation

- Flying: strafing leans the torso and head into the strafe, forward flight
  pitches the torso a little with the legs; landing straightens it.
- Shot (player or NPC): tipped back, settled in 300 to 900 ms by strength;
  two quick hits add up.
- The body mode stays vertical; a horizontal (hands and knees) avatar
  isn't tilted.
- The head and view don't pitch: a hit or forward flight bends the torso
  (and legs in flight) while the head stays on its tracked pose.
- Strafing in the air rolls the torso, the head and (less) the view, never
  past 15 degrees; comfortable in VR.
- Idle avatars do no tilt work (only springs away from rest tick).

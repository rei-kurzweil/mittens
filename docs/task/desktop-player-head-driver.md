# Desktop player: a head driver beside the root driver

Date: 2026-12-06

Status: first cut landed (`InputTransformMode.pitch_target`, ec163216), used
by Subway Station only. Moving it into the player rig is proposed.

Related:

- [avatar-control-desktop-vs-vr-divergence.md](./avatar-control-desktop-vs-vr-divergence.md):
  the older desktop topology, where Input *is* the head (`I { T { AVC } }`)
  and there is no root at the feet.
- [avatar-control-head-driven-redesign.md](./avatar-control-head-driven-redesign.md):
  how AVC bends the spine under a driven head (unchanged here).
- [hand-pose-driver-simulation.md](./hand-pose-driver-simulation.md): desktop
  hands, the same "the desktop rig has no driver here" gap for the hands.
- [subway-npc-raiders.md](./subway-npc-raiders.md): the two-player desktop
  tests that found this.

## The split

AVC is the same on desktop and XR. It reads a root (its movement target, at
the feet, carrying the capsule, Gravity, Velocity, floor contact, train
carry) and a head target under it, and solves the body between them. What
differs is what drives those two:

| | Root (feet) | Head target |
|---|---|---|
| XR | `InputXRGamepad`: move and turn (yaw only) | `InputXR` / `PoseInput`: the headset pose, full rotation, local to the root |
| Desktop, before | the scene's `I` (Input): move, yaw **and pitch** | nothing (`PoseInput {}` with no source): fixed at `(0, eye_height, 0)` |
| Desktop, now (Subway) | `I`: move and yaw | `I`'s pitch, via `pitch_target("../#local_head_target")` |

This is a body-versus-no-body problem, not desktop versus XR. A camera-only
desktop rig (most `fps_rotation()` examples) drives the eye itself, so
pitching it is right. A rig with a body standing on the floor must keep the
root upright: whatever stands on the floor yaws, and the head looks up and down.

## What the unsplit desktop rig did

Pitching the root about the feet, with the head target 1.6 m above it:

- once pitched, turning swung the head (and the avatar and camera under it)
  round a circle about the feet: the avatar orbiting a point;
- the capsule tilted with the root, so the floor held the body up (Miku
  levitating, made more visible in third person);
- the tipped root went over the network as-is: remote bodies tipped into
  the floor or lifted (7c6e73dd patched the send side, now reverted);
- possibly: riding the train moved the player about the train's distance
  in another direction. Unconfirmed; retest with the split in place before
  digging into `attachment_carry.rs`.

## Landed

- `InputTransformModeComponent.pitch_target: Option<ComponentRef>`; MMS
  `InputTransformMode { fps_rotation() pitch_target(ref) }`. With
  `fps_rotation`, the driven Transform gets the yaw only and the target gets
  a local pitch about X (its translation kept). The target is resolved from
  the mode component, cached per Input, and re-resolved when the cached id
  is no longer a Transform under that Input (an avatar switch rebuilds the
  head target under the same name).
- The pitch turns about the head target's avatar head mount (AVC's head
  mount, when the AVC is a child of the target), not about the eye point at
  the target's origin. AVC hangs the head bone about 14 cm from the eye
  (`head_target_offset`) and the body from the head bone, so pitching about
  the eye swung the head bone on that arc and lifted or lowered the whole
  body a few cm. A headset pitches round the neck, so XR never saw this.
- Subway Station's desktop Input uses it.
- `peer_players` sends root and head unchanged again (the rig now has XR's
  shape).

## Proposed next

1. **The rig owns it.** `rooftop_player` builds (or configures) the desktop
   look so scenes don't need to know the head target's name: a scene's
   desktop locomotion becomes `local.desktop_locomotion(speed)` or similar,
   with `pitch_target` set inside the rig. This fixes every desktop scene that
   uses the player in one place. They currently keep the pitched root.
2. **Later, maybe: a desktop head driver.** Replace the empty `PoseInput {}`
   with a component that takes mouse pitch (and, later, small head offsets:
   lean, crouch peek) into the head target, as `InputXR` does for the
   headset. Input then only moves and yaws. Only worth it if (1) grows more
   than the pitch.
3. Remove the fixed `next_head.update_transform([0, eye_height, 0])` reset's
   rotation side effect on avatar switch, or re-apply the cached pitch so
   the view doesn't snap level after switching (now: it snaps level, then
   returns to the cached pitch on the next mouse motion).

## Open: Miku on desktop (2026-12-06 flat test)

- After the split, Miku first stood above the floor; after falling onto the
  tracks her feet met the floor. Walking (WalkingIK stepping) works for
  Mitten but not for Miku. A body whose legs don't find footholds (the stepper
  waits for both feet's support within `SLOPE_GAP`) hangs at its capsule
  height, so the two may be one problem. Check with the editor's settings
  panel "Walking gait" overlay (editor active, avatar selected), which shows
  the stepper's reason, on the platform and on the tracks.

## Performance

The per-frame cost is one cached id check (a Transform lookup and a parent
walk of at most 16) while rotation input is active; the subtree query runs
only on a cache miss. No allocations per frame.

## Validation

- Unit: `fps_pitch_goes_to_the_pitch_target_and_the_root_keeps_the_yaw`
  (input_system.rs).
- Flat, one window: look up and down and turn in first and third person;
  the body stays in place and upright, the view pitches. Mitten and Miku
  stand on the floor. Switch avatar and look again.
- Flat, two windows: the other player's body stays upright; only its head
  pitches.
- Ride the train: no drift away from the car.

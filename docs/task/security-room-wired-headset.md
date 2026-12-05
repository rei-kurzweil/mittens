# Security room: a wired VR headset plugged into a monitor

Date: 2026-12-05

Status: proposed. Replaces the headset's stand (unit keys and View key) in
`control_room/remote_headset.mms`. The cord is IK first (no engine work, no
secondary motion); [rope pins](secondary-motion-rope-pinned-ends.md) are a
later upgrade.

## Outcome

No pedestal. In a corner of the security room the headset hangs on a wall
hook, with a sign:

> 1. Pick up the headset  2. Grab the cord's plug  3. Plug it into a monitor
> 4. Put the headset on

The headset has a cord ending in a plug. Each of the three monitors has a
socket. Plug into a monitor, put the headset on, and you are in whatever
that monitor shows: a camera, or a drone (any monitor's Camera key can
switch it to the drone). B or Y, taking the headset off, or pulling the
plug brings you back; A goes back in while worn and plugged.

## Today

- `remote_headset.mms`: a stand with one key per unit (four cameras, plus
  Drone 1 added by `add_unit`) and a View key; put the headset on your head
  slot (or press View) to enter the selected unit. B / Y / grip come back
  (Y since 2026-12-05).
- The headset is three boxes: visor, glowing lens, a flat strap.
- `control_room.mms` builds the headset beside the right-hand wall and
  feeds it one unit per camera; the Subway Station adds the drone.
- Monitors show `feeds` (one per camera), cycled by each keyboard's Camera
  key; Arm and Scan act on `cameras[monitor.selected()]`.

## Design

### The headset

- Visor (as now) with a soft face cushion.
- Side straps from the visor's sides to the back.
- A top strap over the head, from the visor's top to the back.
- A battery pack at the back: a cushioned curved block, a section of a
  torus (`R.partial_torus`) round the back of the head, with a slightly
  larger, softer-coloured section inside as the cushion.
- The visible parts in one `CombineMesh` (one draw); one box collider and
  `Raycastable` for grabbing. The cord leaves the battery pack.

### Hook and sign

- A wall hook (a short bar) in the corner where the stand was, with a
  `Zone.sphere(...).receive_drops(0)`: let go of the headset near it and it
  hangs there. The headset starts on it.
- The sign: glowing text on a dark panel beside it (the keys' text style),
  the four steps above.

### Plug and sockets

- The plug: a small grabbable box at the cord's end.
- A socket on each monitor (on the bezel's side, toward the desk): a drop
  zone like the hook's. `ZoneDropped` with the plug snaps it in (attached to
  the socket, posed into it) and records that monitor as the headset's.
  `GrabStart` on the plug unplugs it.
- Only the plug is accepted (`equipment_kind`-style check on drop).

### What you're in

- Plugged into monitor m, wearing the headset: you're in the unit behind
  monitor m's current feed.
- The monitor's feed changing while you're in it (its Camera key, or the
  other player's control state) moves you to the new unit (leave, enter).
- Unplugged while in: you come back. Worn but not plugged: nothing; the
  view hint says "Plug the cord into a monitor".

### The drone as a feed

- `control_room` takes `units` beyond its cameras: the drone's turret is a
  surveillance camera result, so it has a `feed`. Feeds become cameras then
  extra units (the drone); a monitor's Camera key cycles through all.
- Arm and Scan act on the unit behind the monitor (the drone's
  `set_armed` / `set_scanning` for the drone), not `cameras[index]` (which
  would be out of range).
- The shared control state's `monitors` already store a feed index; its
  `turrets` stay one per camera. Drone arming goes through the control
  state as a separate entry (so both players' rooms agree).

### The cord

- A skinned tube: a joint every ~10 cm (16 for 1.6 m) from the battery
  pack, `Armature.joints(...).give_automatic_weights()` over a tube made of
  short cylinders, one per bone (rings at every joint so it bends there),
  in one `CombineMesh` if skinning a combined mesh works, else checked.
- **First: IK only.** `IKChain.fabrik(iterations, tolerance)
  .target(plug).end_effector(last_joint)` as a child of the cord's root
  joint (the root joint rides on the battery pack). The engine's FABRIK
  solver takes any number of bones, and MMS can already wire target and end
  effector by reference (resolved lazily by `IKSystem`); this is its first
  MMS user, so check it on device. No secondary motion.
  - What it looks like: the chain reaches the plug and keeps each bone's
    length. With slack it keeps whatever shape it had (it bunches up and
    preserves its topology); it never falls or swings (no gravity, no
    velocity). Pulled past its length it goes straight and falls short of
    the plug.
  - Its rest shape (built hanging in a loose U below the hook) is where
    the slack starts, so the first frames look like a hanging cord.
  - Cost: one FABRIK solve of 16 bones a frame (a few hundred vector ops)
    and 16 joint transform writes. While neither the headset nor the plug
    has moved for a moment, the script sets the chain's weight to 0 so it
    costs nothing at rest.
- **Later: rope.** `SpringBone ... .pin_end(plug)` (rope ticket) for sag and
  swing, if the IK cord looks too stiff.

## Slices

1. **Headset model.** Straps, battery pack, cushion; one combined draw plus
   a collider. *Validate:* it reads as a headset on the head slot and in
   the hand; the battery pack sits behind the head without clipping the
   avatar's view.
2. **Hook, sign, no stand.** Remove the unit keys and View key; hook with
   its drop zone; sign. Temporary: wearing enters monitor 0's unit (until
   the plug exists).
3. **Plug and sockets** (no cord yet: the plug is a separate grabbable
   tethered by nothing). Plugging chooses the monitor; feed changes follow;
   unplugging returns. *Validate:* all ways back (B, Y, take off, unplug)
   restore the player's view and walking.
4. **Drone as a feed.** Cycle to Drone 1 on any monitor; Arm / Scan act on
   it; control state entry for its arming.
5. **The cord, IK.** The skinned tube from the battery pack, FABRIK to the
   plug; weight 0 while both ends are still. *Validate:* the cord follows
   the plug in a hand, in a socket and on the hook; bones keep their length;
   frame time with the cord idle and moving.
5b. **(Later) the cord as rope**, after rope slice 2: replace the IK chain
   with a pinned spring chain.
6. **Tension pulls the plug.** Walking further than the cord allows pops
   the plug out of its socket (unplug, drop it). With IK the script
   measures it (headset-to-plug distance past the cord's length); with rope,
   `tension()`.
7. **Sync.** The other player sees the headset and plug where they are
   (grabbable sync, as the vent grates) and which monitor is plugged.

## Open questions

- Cord length: 1.6 m reaches from the monitors to the stool; longer lets
  you stand in the room but drags more.
- Should the hook be on the right-hand wall where the stand was, or by the
  desk's end next to the Mitten spawner?
- Two players and one headset: does the second player get their own
  headset (a second hook), or is one shared?

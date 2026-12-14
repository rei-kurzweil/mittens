# Rooms: which room a walking NPC belongs to

Status: open question (2026-12-14), not scheduled. Split out of the native
room state's [first version](room-system-distance-streaming.md#revision-2026-12-13-room-state-first)
so the room work can start without deciding it.

## Background: what room membership does

In the first version, a `Room`'s subtree is its contents. When the viewer is
more than `load_distance` links away, the room is unloaded and everything in
its subtree stops being presented:

- its draws and lights are skipped;
- skinned meshes get no GPU deformation job and no bone upload;
- secondary motion (hair, cloth) pauses.

Joint posing keeps running, so an unpresented NPC can still aim, fire and be
hit. The skinning part is where most of an NPC's cost is: hiding two moving
NPCs' draws in the [Sakura profile](sakura-rooftop-cpu-profile.md) saved only
about 1.2 ms, because skinning and deformation kept running.

Things outside every room are always presented.

## The problem

Props stay where they're put, so topology describes them correctly. Placed
and thrown objects join a room once they come to rest (the settling rule in
the room proposal). NPCs walk around and never rest for long, so topology
alone can't track them.

Example: an NPC is spawned under the armory room and walks to the lobby,
where you are. The armory is two links from the lobby, so it's unloaded.
By topology the NPC still belongs to the armory, so **it would vanish in
front of you**. Membership that follows the tree is wrong for walking NPCs,
not merely suboptimal.

Today that can't happen, because scripts spawn NPCs outside every room (for
example under `subway_mitten_raiders`' own root, or a train car). They are
always presented: safe, but nothing is saved for them.

## What scenes do now

The radio tower already does a script version of option (a).
`subway_mitten_raiders.mms` (`update_drawn`) calls `options.visible_at(center)`
for each raider, at most four times a second per raider and spread across
frames. It calls `set_rendered` and `set_presented` only when the answer
changes. `radio_tower_scene.mms` answers with `!station.indoors() ||
station.contains(point)`. It works, but each scene has to wire it up.

## Options

### (a) Locate by position (recommended)

A marked actor root takes its room from a point test of its position (for
example its center or hips) against the graph's region boxes, at most 64 per
graph, as a flat loop. The test runs on frames it moved, or at a capped rate
like the radio tower's four times a second. The NPC stays where it is in the
tree; only its room is decided by position.

- Matches what the radio tower does by hand, done once in the engine.
- Cost scales with moving NPCs, not with scene size.
- Needs hysteresis at region boundaries so an NPC standing in a doorway
  doesn't flicker between rooms. In practice the room on the other side of a
  doorway is usually loaded anyway (load distance 1).
- Outside every region, the NPC is always presented.
- Undecided: what marks an actor.
  - An explicit component on the root (name to decide, for example
    `RoomMember.by_position()`). Clear and opt-in, but every NPC prefab has
    to remember it.
  - Automatic for roots with an `Armature` or an NPC component. No authoring,
    but the rule is implicit and may catch things it shouldn't (a skinned prop).

### (b) Reparent on room change

When the NPC's position enters another room's region, the engine moves its
subtree under that `Room`. Topology then stays the only rule.

- Reparenting a live actor touches weapons in hand, mounts (an NPC riding a
  train), replication links, cached ancestor indexes and script handles that
  assume a parent.
- Its position test is the same as (a)'s, so (b) adds the reparenting risk
  without saving any work.

### (c) Leave NPCs outside rooms

They are always presented, as now. This is the simplest option, but it gives
up the skinning savings that motivated room state in the engine. It is the
default until (a) or (b) lands.

## Questions to answer first

- Which point locates an NPC: root, hips or center? `npc_mitten` already
  exposes `center()`.
- Update rate: every moved frame, or capped and spread across frames as the
  radio tower does? What is the visible lag at a capped rate when an NPC walks
  into your room (it must be presented before you can see it)?
- Mounted NPCs (riding a train or truck): locate the NPC itself, or follow
  the vehicle's room?
- Multiplayer: each machine presents for its own viewer, so a replicated NPC
  is located locally on each peer. Confirm nothing replicated depends on it.
- Should `RoomLoaded` drive the NPC script's `set_presented`, or should the
  engine's presented state replace that script function entirely?

## Validation

- An NPC walking from an unloaded room into yours is drawn and deformed
  before it comes into view, with no stale pose.
- An NPC walking away into a room two links off stops deformation jobs and
  bone uploads (counters), and keeps aiming, firing and being hit.
- An NPC standing in a doorway doesn't flicker.
- Measure two and four NPCs in unloaded rooms, with and without this:
  `skin_ms`, bone upload bytes, `gpu_deform_ms` and frame-time tails.
- Port the radio tower's `visible_at` wiring and compare.

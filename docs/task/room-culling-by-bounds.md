# Room culling by bounds: everything inside a room goes with it

Status: proposal (2026-12-04). Builds on the MMS room graph
(`assets/components/room_graph.mms`) and the native plan in
`room-system-distance-streaming.md`.

Update 2026-12-14: the native room state's
[first version](room-system-distance-streaming.md#revision-2026-12-13-room-state-first)
decides membership by component topology (a Room's subtree is its contents),
not by bounds. Moved objects join a room when they come to rest. Strays
outside every room are counted and shown rather than culled automatically.
The problem statement and validation walk below still apply.

## Problem

A room hides only what a script lists in its `views`. Everything else
draws wherever you are. On the Subway Station, from the pool hall you
can see, through a hole shot in the wall:

- the spawn armory's cabinets on the lower platform (`armory.root`);
- the vent grates (`vent.root`) and the blast doors (`control.root`);
- the entrance tunnels and track, and the mountain (`terrain.root`);
- the train, shields, panels, drone and pickups (all scene-level roots).

These are created at the scene's top level, beside the room-managed
groups, and nobody added them to a room. Each was a separate oversight,
and every new prop is another chance for the same one. The cost lands on
the GPU, on recording, and on the light buffer (lights in unlisted
subtrees stay too).

## Missing abstraction

Rooms should own what is inside them by default, decided by where it is,
not by which list a script remembered to add it to.

## Proposal

Native room culling in the renderer, fed by the room graphs:

1. **Room volumes.** A graph registers each room's zones as its volumes
   (`room_box` zones, in world space via the zone's transform, so
   building-local graphs such as the apartments work too), plus the
   room's loaded flag. Up to 64 rooms per world to start with, so a
   room set is a `u64` mask.
2. **Membership per instance.** When a renderable instance is registered
   or its world transform changes, compute its world AABB (mesh local
   AABB × transform; `graphics::bounds::mesh_local_aabb` exists) and the
   mask of room volumes it touches. Static instances do this once;
   moving ones (train, mittens, bolts) on the frames they move, at
   about 64 box tests each.
3. **Rule.** An instance with an empty mask isn't room-managed (outside;
   the scene's interior/exterior switch still applies). Otherwise it
   draws iff `mask & loaded_mask != 0`. Something that spans rooms (track
   through two stations, a long wall) draws while any of them is loaded.
4. **Cost.**
   - A room change rebuilds the draw cache, as a `set_rendered` switch
     does now, with one AND per instance: O(instances) once per room
     change, nothing per frame.
   - Lights follow the same rule by their position and range, so a
     room's lights leave the 64-light buffer with it.
   - The hidden-subtree set (`set_rendered`) stays for explicit
     switches; the two combine (hidden if either says so).
5. **Opting out.** `RoomCulling.off()` on a subtree keeps it drawn
   wherever you are, for things meant to be seen across rooms (the sky
   through the pool hall's windows, a window's view).
6. **MMS.** `room_graph` registers its rooms' zones and pushes its loaded
   set on every change (`Rooms.set_loaded(graph, ids)`). Views stay
   useful for explicit groups (a room's lazily built contents) but are no
   longer required.

## What it doesn't fix

- **Huge single meshes** (the mountain's shell, one combined tunnel mesh)
  touch every room and still draw from all of them. Split them by room:
  the track already comes in 40 m segments, and the tunnel rings can be
  one mesh per ring.
- **Simulation.** It only stops drawing. Scripts and animation under
  culled rooms keep running; pausing those is the "presented" switch
  hidden mittens already use. The native room state's
  [first version](room-system-distance-streaming.md#revision-2026-12-13-room-state-first)
  adds engine consumers (GPU deformation, bone uploads, secondary motion).

## Quick fixes meanwhile (scripts only)

Attach each stray root to the room it stands in:

| Stray | Room |
|---|---|
| Armory cabinets | `stations.lower` |
| Vent grates | The vent room's view |
| Blast doors | The station room each one stands in |

The entrance tunnels and track would need a room each. Every fix of this
kind is the same bug fixed once, which is why the native rule is
proposed.

## Validation

- From the pool hall with holes shot through, `drawn` and `lights` in
  the perf readout fall to the pool, tiled hall and washroom plus
  outside-managed things.
- Walking station to station shows no pop-in at doorways
  (load distance 1 already preloads neighbours).
- Record a walk before and after: `drawn`, `gpu_ms`, `record_ms`.
- A moving train crossing room volumes appears and disappears with them.
- Mittens hidden this way still fight (logic runs; they're also
  "unpresented").

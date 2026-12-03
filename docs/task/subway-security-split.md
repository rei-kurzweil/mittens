# Subway Station: split subway_loop_security.mms

Date: 2026-12-02

Status: proposed (not started).

`assets/components/towns/subway_loop_security.mms` is about 540 lines and
holds several rooms' worth of responsibilities:

- the corridor and its stairs down, the blast doors, surveillance cameras
  and the control room with its wall map (the security wing proper);
- the tiled hallway, the washroom (stalls, stall doors, mirror) and the
  lazily built pool hall with its roof cap over the mountain (the tiled
  wing).

Proposed split, by room family:

- `subway_loop_tiled_wing.mms`: the tiled hallway geometry and lights, the
  washroom builder, the pool hall build and roof cap, their room-graph
  specs, and the stall doors' connect/disconnect.
- `subway_loop_security.mms` keeps the corridor, stairs, room, doors,
  cameras, wall map and their room-graph specs.

Constraints: keep each CombineMesh as it is (one batched draw per material
per room, no per-part draws), keep lazy builds lazy, and keep collision
outside the room views. The scene registers both modules' rooms with the
room graph. Validate: the scene loads, each room draws only near you, the
washroom/pool build once, stall doors still sync, captures still hold
their station.

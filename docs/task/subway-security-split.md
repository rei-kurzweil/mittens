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

### Surveillance weapon boundary

Move weapon models and fire adapters out of `surveillance_camera.mms` when
splitting the security components. Keep one shared turret tick and avoid
adding a per-camera or per-weapon callback for idle cooldowns. Validate
manual and automatic fire, disarming, and the platform launcher's cooldown;
compare the turret tick profile with the same number of active cameras.

Keep the example's combat callbacks with its combat setup when separating
`examples/subway-station.mms` by responsibility. Verify that camera splash
still reaches the raiders and the local combat-health path when enabled.

### Turret damage and monitor presentation

Keep hull and ammo hitboxes with the turret assembly and share its disabled
or destroyed state through the control state. Keep monitor presentation
local and any static animation on a single material update per room.
Validate stun and repair, permanent loss, ammo blast replication, switching
to a dead feed, and headset exit. Compare active monitor instances and
turret update cost with static disabled and enabled.

Radio Tower supplies its own station camera list to the shared interior.
Keep camera specs and frame-relative placement together when extracting the
surveillance assembly. Validate the original subway camera labels and rocket
launcher, plus the rotated Radio Tower mounts, room lookups, and camera feeds.

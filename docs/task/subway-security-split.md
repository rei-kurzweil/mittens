# Subway Station: split subway_loop_security.mms

Date: 2026-12-02

Status: started. The tiled wing is out (2026-12-26, unbuilt:
`towns/subway_tiled_wing.mms`), as Line 1 now uses it too; the upper station
also left `subway_loop_stations.mms` (`towns/subway_upper_station.mms`). The
doors, cameras and control room parts below are still to do.

`assets/components/towns/subway_loop_security.mms` is about 540 lines and
holds several rooms' worth of responsibilities:

- the corridor and its stairs down, the blast doors, surveillance cameras
  and the control room with its wall map (the security wing proper);
- the tiled hallway, the washroom (stalls, stall doors, mirror) and the
  lazily built pool hall with its roof cap over the mountain (the tiled
  wing).

Proposed split, by room family:

- `subway_tiled_wing.mms` (done): the tiled hallway geometry and lights, the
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

### Doors from outside the wing, and the control room's walls (2026-12-10)

`subway_loop_security.mms` is now about 750 lines and
`control_room/control_room.mms` about 540. The rocket silo
(`towns/subway_loop_silo.mms`) added a third blast door through
`extra_doors` and a doorway in the control room's right-hand wall through
`right_door`, next to the existing `vent` opening in its back wall.

When splitting:

- Move the blast doors (specs, `door_frame`, map buttons, control-state
  wiring) into a `subway_blast_doors.mms` that takes door specs from any
  room module, so the silo, the stations and the security wing each supply
  their own instead of appending to the security wing's list.
- Give `control_room` one `openings` list (wall, offset, width, height)
  in place of `vent` and `right_door`, built by a single wall-piece
  helper; keep the walls in one CombineMesh with colliders beside it.

Validate: the three doors start in their states (the silo's shut), their
map buttons toggle them on both players, the security room's vent and
side doorway line up with the vent duct and the silo hall.

# Indexed scene queries: zones, LOD, rooms

Status: open, 2026-12-23. Found mapping transform changes
([transform fan-out map](transform-fan-out-map.md), hotspot 4;
`examples/transform-fan-out.mms`, "Index the rescanners").

Related: [room system distance streaming](room-system-distance-streaming.md),
[generalized LOD policy](generalized-lod-policy-and-selection.md).

## Problem

Three systems rescan everything every frame whether anything moved:

- Zone observation (`system/zone_observation_system.rs`): every enabled
  event-zone sensor x every non-static mover, geometry resolved per zone per
  frame, AABB tests O(sensors x movers), then the narrow phase.
- LOD (`system/lod_system.rs`): the viewer against every LOD's world
  position.
- Rooms (`system/room_system.rs`): the viewer against every room's region
  zones (region resolution cached by query revision).

These grow with the scene, not with what's near the viewer or what moved.
Full-length Line 1 (hundreds of rooms, LODs on every car and tunnel piece)
makes them matter.

## Proposals

- Zone observation: use a broad phase for sensor-mover pairs. The collidable
  index already keeps zones and movers; sensors could join it (or a sensor
  BVH refitted from the contact feed), and pairs come from overlap queries
  around movers that moved since last frame, plus sensors that moved.
- Rooms: test the viewer against the current room and its neighbours only
  (the graph has them); a full scan only when the viewer is in no known
  room. Shares the room-cap work in the streaming discussion.
- LOD: a coarse grid or BVH of LOD centres queried around the viewer, with
  the far set updated at a lower rate (LOD switches are not frame-exact).

## Validation

- Counters already exposed: `zone_sensors`, `zone_movers`, `zone_pairs`
  (`Performance.get_timings_per_frame`); add LOD and room test counts.
- A scene with many sensors and few movers keeps pairs near the movers'
  neighbourhoods; ZoneEntered/Exited events unchanged in the existing tests.

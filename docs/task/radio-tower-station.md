# Radio Tower station (proposal)

Bring the Subway Station's interior into Radio Tower as a station on the
trestle line: a large box of pool tiles with grass on top that the train runs
through. Inside are the lower platform with two auto machine-pistol turrets,
the stairwell, the upper platform, the security corridor and room, and the
boiler room. None of the interior loads until the player enters the station.

## What exists

- `subway_loop_stations(layout, dark)` builds the lower hall, the stairwell
  and the upper hall at `subway_loop_layout()` coordinates. The track runs
  along X at z = -30 and y = 0, and the interior extends toward -Z.
- `subway_loop_security(layout, dark, player, options)` builds the corridor,
  the security room (control room, monitors, scope), the washroom and pool,
  and the four surveillance cameras. It needs `subway_control_state` (doors,
  turrets, monitors), `camera_rooms`, `locate`, `extra_targets` and several
  callbacks from the scene.
- `subway_loop_boiler_room` and `subway_security_vent` come with their own
  rooms and links.
- `examples/subway-station.mms` (about 1,080 lines) assembles these parts.
  It creates the room graph (`room_graph`, `room_box` zones in world
  coordinates), the deep/east/west/back loading zones, the camera to room
  table, the scope view, captures, raiders and the armory.

## Proposed approach

1. Extract the interior assembly from `subway-station.mms` into
   `assets/components/towns/subway_interior.mms`: stations, security wing,
   boiler room, vent, control state, camera wiring and the room graph with
   its zones. Its options would be the player, the socket/host, the health
   callbacks, `frame` (a parent T, so the whole interior and its room zones
   can be placed and turned), which rooms to include, and the camera specs.
   The Subway Station keeps its terrain, train, raiders, armory, roads and
   loading zones, and calls the module. This is also the proposed split of
   the oversized scene file.
2. Radio Tower places the interior under a frame. The lower track must line
   up with the trestle: the bed's bottom is at y = 2.5 and z = 30, and the
   interior is turned so it extends toward +Z, away from the ring. The
   station's middle is at s = 100 on the line (world x = 0).
3. **Station box:** pool-tile walls and a roof with a grass top, sized to
   the included rooms. Without the pool and washroom that is roughly 65 m
   along the track × 40 m deep × 15 m tall. The track enters and leaves
   through simple openings, with no tunnels or portals. Supports at
   s = 75 and s = 125 fall inside or against the box, so the line's supports
   skip the box's span.
4. **Loading:** the box's outside, with the openings and the track through
   it, is always drawn, with distance LOD (plain box from 40 m, gone by
   100 m). The interior is hidden until the player enters the box, which
   starts the room graph at "lower". Leaving the box hides the interior
   again.
5. **Turrets:**
   - The lower platform gets two auto machine-pistol turrets as camera
     specs 4 and 5 (rooms "lower").
   - The security wing's existing cameras come along, so the control room's
     monitors work.
   - Their hostility comes from the control state as in the Subway Station.
6. **Train:** `radio_tower_line` takes `station = 100`, so the train stops
   for 12 s each way, with its doors at the platform edge (1.6 m from the
   track).
7. **The upper line:** the upper platform connects to a second line,
   perpendicular to the first (along world Z, as the Subway Station's upper
   line runs along Z above the lower one). It leaves the box on a trestle
   of its own, with the same girders, alternating supports and beacons, and
   the same track LOD.
8. **From a distance:** both lines exist only up to the station's walls.
   Their stretches inside the box belong to the interior and stay hidden
   until you enter, as do both platforms. The `radio_tower_line` pieces get
   split at the box, so the outside parts draw on their own. The exact
   distances and the switch at the doorway are to be fine-tuned in the
   headset.

## Open questions

- Include the washroom and the pool hall? The pool hall is 19.5 m tall
  (it rises above the Subway Station's mountain).
- Which way does the upper line leave the box (toward the ring, or away
  from it), and how long is its first stretch? Does a second train run on
  it?
- Do raiders come along, or only the players and the turrets?

## Validation

- `cargo test` for both scenes. The Subway Station must be unchanged after
  the extraction: same names, rooms, links, cameras and loading.
- In XR or desktop (`MITTENS_VIEW=desktop`): approach the station from the
  spawn, enter it, check that the room graph loads, ride the train through,
  and check the draw counts and lights with `MITTENS_PROFILE=1` outside and
  inside the box.

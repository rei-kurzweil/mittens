# Radio Tower station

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

## Progress

- [x] `assets/components/towns/subway_interior.mms` builds the
  stations, vent and grates, security wing, boiler room, camera rooms and
  room graph, with the security room's map. The Subway Station passes its
  tunnels, portal entrances, map and combat callbacks in, and starts the
  graph itself.
- [x] Radio Tower mounts that interior, the cameras, and its room zones in
  a rotated frame. Both floors, their approach track, and the service rooms
  draw through the room graph. The washroom and pool still build on demand.
- [x] A stepped shell fits the halls, stairwells, tunnels, and service rooms.
  Both tracks have clear portals. The lower train stops at
  the station, and the upper line runs 100 m outside with no moving train.
- [ ] Add distance LOD to the exterior shell. Check the portal approach,
  train alignment, station and cloud framing, and room transitions in XR.
- [x] Move shell construction and vertex AO into reusable
  [MMS geometry bake calls](mms-geometry-bake-passes.md).
- [x] Switch off the sky, skyline, outdoor platforms, and exposed trestles
  while the local player is inside. Short tunnels at the lower portals
  keep the approach enclosed. The exterior returns beyond the openings.
- [x] Radio Morning adds a wider spawn deck, shallower side platforms and
  a lowered approach to the rocket cabinet. The security room's paw controls
  spawn raiders on the pickup deck just south of the pool. The third raider
  takes the truck along the ramp and through the west rail portal.
- [ ] Spawn rockets and shields (2026-12-09, unbuilt here). Both Radio
  scenes now have the following:
  - **Spawn cabinet:** a cabinet of silver STA rounds (15, restocking, no
    weapons) at the centre's south edge, facing the spawn.
  - **Raiders:** they get their leg rockets only from that cabinet, which
    is on flat ground with their spawn.
  - **Shield power-ups:** the Subway Station's shared arena power-ups. Blue
    ones sit by the spawn, by each armory and, in Morning, at the halt. A
    yellow one sits on the roofs block.
  - **Indoors:** both hide with the exterior.
- [ ] Radio Morning's outdoor halt (2026-12-09, unbuilt here):
  - **Line:** the lower line now starts at x -120, about 100 m west of the
    spawn, so its west end stop is a halt beside the track. That stop is a 29 m platform at the car floor's
    height, with a yellow caution line. The line leaves out its support
    tower there (`clear`).
  - **Lot and lights:** a parking lot sits 0.36 m below the platform on the
    south side, with a step and two bays. Concrete cylinders carry four tall
    street lights. From 70 m away it is two boxes (`far_stand_in`).
  - **Road:** from the pickup deck it runs west along z 12, climbs to the
    lot's height, then turns north to the lot, at right angles to the track.
    It is drawn in chunks of about 50 m, each with its own LOD: deck and
    markings near, nothing from 220 m. Collision stays at every distance.
    It no longer goes onto the rail bed (`radio_morning_halt.mms`,
    `radio_morning_road.mms`).
  - **Raiders:** they drive or walk to the halt and wait at their spot on
    the platform. They board when the train stands at the halt, and step off
    at the station as the Subway Station's train riders do (`halt` and
    `train` in `subway_mitten_raiders`).
  - **Playtest:**
    - drive the truck to the lot;
    - add three raiders and watch them board;
    - check that the platform lines up with the stopped train;
    - check the street lights and the far boxes.
  - **Later:** remove platforms where that makes the way to the armory and
    the truck clearer.
- [ ] Radio Morning raiders fetch leg rockets first (2026-12-09, unbuilt
  here). The road's west stretch now runs at z 12, 4.4 m wide. That puts it
  between the north tower (face at z 9.75), which the pickup used to scrape,
  and the ring block beyond (from z 14.5), and under their truss.
  `radio_tower_layout` now owns the walkable trusses (`walkways`). In Morning
  the south-west block's truss to the west block starts at its north-west
  corner and lands west of the south-west tower, which it used to run
  through. The raiders spawn without rockets and walk to the silver cabinet
  by the spawn. Outdoors they walk only on flat ground: the centre and the
  pickup deck. `radio_tower_paths.mms` plans a straight walk, or one that
  turns where the deck meets the centre. An earlier 3D graph over the decks
  and sloped trusses to the west armory was removed (2026-12-09). The
  sloped trusses are optional, for players. The station interior keeps its
  march route with stairs. The driver sets off only once it has its pair.
  Any NPC with a rocket supply now fetches rockets only while nobody is in
  view, and resumes the walk after the fight. The east cabinet's roof has no
  walkable way up, so it is skipped. Client puppets still show starter
  rockets (the link doesn't carry leg equipment yet). Playtest: spawn three
  raiders, watch the cabinet run and the truck's trip past the tower, and
  check that the shelf empties and restocks on the client.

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
3. **Station shell:** grass-topped pool-tile panels fit around the enclosed
   rooms. The trains pass through simple openings in the shell. Supports at
   s = 75 and s = 125 fall inside the hall's span and are omitted.
4. **Loading:** the shell draws from outside. Entering the station draws
   the current room and its neighbors. Leaving hides the interior again.
   The exterior distance LOD remains a follow-up.
5. **Turrets:**
   - The lower platform gets two auto machine-pistol turrets. The upper
     platform has a third camera and pistol. All three feed the monitors.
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

## Decisions

- **Washroom and pool hall come along.** They are part of
  `subway_loop_security` already: the washroom is built the first time you
  come near it, and the pool hall is a room of its own in the room graph.
- **Frame:** subway coordinates turned half a turn about Y and raised
  2.5 m, so the lower track (subway z = -30, y = 0) lands on the trestle's
  bed (world z = 30, y = 2.5) and the interior extends toward +Z, away from
  the ring. World (x, y, z) = (-x, y + 2.5, -z) in subway coordinates.
- **The shell follows the occupied spaces.** The front hall's roof is
  approximately 9.6 m high in world space. The taller halls and boiler room
  sit behind it, with narrow masses for their passages and ventilation.
  A tiled facade fills in while the pool room is hidden.
- **Join shading.** Native geometry passes emit panels for the exposed
  parts of the MMS room boxes. Support edges 0.55 m and 1.1 m from each join
  give the vertex bake samples inside the rounded corners of the fade. The tile and grass shaders
  get the occlusion from the mesh UV attribute while their textures remain
  world-projected. The wall, roof, and temporary pool facade each stay in a
  material batch.
- **Lower line:** it passes through the front hall along X, so
  the supports at s = 75 and s = 125 are dropped. The cloud bank at
  (21, 10, 33) moves out of the cube.
- **Upper line:** the subway's upper line runs along Z at world x = -12,
  10 m up. Its southern part stays inside the cube; it leaves the cube's
  north wall (z = 77) on its own trestle, away from the ring. The first
  stretch is 100 m, with no train at first.
- **Raiders are opt-in** through the security room's paw buttons in Subway
  Station and Radio Morning.

## Open questions

- Fine-tune the switch distances and the doorway where the interior starts
  loading, in the headset.

## Requested next (not started)

- **Mitten raiders in Radio Tower, with navigation.** Superseded: outdoors
  the raiders keep to flat ground (above), so no platform graph is needed.
  The original request: NPC Mittens spawned
  from the security room's paw buttons, as in the Subway Station. The
  raiders there follow hand-written point routes (`march_route`); here they
  need a waypoint graph of the platforms (a node per platform top and truss
  end, an edge per walkable truss) with shortest paths, so they can reach
  any platform. Build the graph from `radio_tower_layout()` and the spans
  that `platforms_and_trusses` already computes.
- **Truss angles:** walkable trusses between platforms run level (90° to
  the vertical) or climb at most 20°. Platform heights and spans are
  re-laid to fit; a ladder or stairwell goes wherever a climb would be
  steeper, including up to the train track.
- **Getting to the trains:** from the ring to the lower line's station
  (stairs or a ladder at a truss support), and the station's own
  platforms.
- **Pickup cargo:** add the Subway Station's `mitten_truck_cargo` plasma
  turret to the Radio Morning truck if the extra firepower is wanted.
- **The distant train stop:** a cabinet of rockets at the line's far end.

## On the roof and at the silo's mouth (2026-12-19, unbuilt)

- Standing on the building was counted as inside, because the feet test
  ran right up to each mass's top. So the outside unloaded and the track,
  portals and train showed. Now feet within `ROOF_STAND` (0.3 m) of a top
  are outside, whatever the margin (`radio_tower_station.mms`
  `in_volumes`).
- Outside the shell, within `SILO_APPROACH` of the silo's collar and
  from 2 m under its mouth to 10 m over it, the graph's current room is
  `silo_top`, not `outside`. Its shaft (`with`) loads early, the outside
  stays drawn, and the sky glow is off. Dropping in no longer pops the
  silo in. The tunnel mouths keep their dark films.

## Validation

- `cargo test` for both scenes. The Subway Station must be unchanged after
  the extraction: same names, rooms, links, cameras and loading.
- In XR or desktop (`MITTENS_VIEW=desktop`): approach the station from the
  spawn, enter it, check that the room graph loads, ride the train through,
  and check the draw counts and lights with `MITTENS_PROFILE=1` outside and
  inside the box.

# Subway Station map

Date: 2026-12-02

Status: first slice written, not yet built or run.

## What's there

`examples/subway-station.mms`: a train shuttling along one line (not a
loop) through a grassy mountain. Under it: the lower station on the
straight, a stairwell (two flights, one landing) up to the upper station on
a dead-ended line crossing above, and the security wing. Outside, each end
runs out of its portal and turns away from the other: west for a while, east
much further past three pool buildings and parked pickups.

Loading: the inside (past the entrances) and the outside (past the
entrances) are built once and drawn or not with `T.set_rendered(bool)` on
zone events on the player's movement root (`deep`, `east`, `west` zones).
They keep their state and collision while not drawn (doors, damage, a built
washroom). `set_rendered` is the engine switch: the World keeps the hidden
roots; render preparation expands them to every component under them (only
when the switches or the topology changed) and the draw cache skips those
components' instances, so renderables added later under a hidden root start
hidden too.

Inside, one floor at a time: the upper station and its wings draw only
while you're above the lower station's ceiling (or in the security wing's
stairs and room, or the stairwell between the stations), the lower station
otherwise (and from the stairwell and the security room, whose monitors
capture it). Zones for now; the plan is a RoomGraph
([room system](room-system-distance-streaming.md)), with an MMS query for
the security room's wall map.

The food court wing (`subway_loop_food_court.mms`): a hallway west from the
upper station beside the security corridor, round a corner into a
stairwell like the lower one (two flights, a landing) that turns back onto a
top landing over the hallway; a walkway runs north from there over the
upper station to the ship's cafeteria (hot dog stand, restaurants, coffee
shop). The food court is built on first reaching the top landing and drawn
only from there on. The mountain's top slants up 0.12 rad now (was 0.1) to
clear its roof; re-bake the portal views.

| Piece | File |
|---|---|
| Plan and measurements | `assets/components/towns/subway_loop_layout.mms` |
| Plain, terrace, mountain, tunnel, ballast, tracks, portals, trees, hill | `assets/components/towns/subway_loop_terrain.mms` |
| Both stations, stairs, the upper line and its parked car | `assets/components/towns/subway_loop_stations.mms` |
| Train following the loop by script, with a station stop | `assets/components/trains/subway_loop_train.mms` |
| Car, bench, handles | `assets/components/trains/subway_car.mms`, `subway_train_bench.mms`, `subway_train_handle.mms` |
| Ceiling fixture | `assets/components/fluorescent_light.mms` |
| World-placed textures (dirt, gravel, concrete) | `assets/components/materials/ground_surfaces.mms`, `assets/shaders/anime-triplanar.frag`, `assets/textures/ground/` |

## To check first

- The car's carry deck (`Mountable.carry()` with board and stay zones, as
  the pickup bed and display car): boarding from the platform through a
  doorway, riding round, and getting off by walking out and away. The car's
  floor exists only in its CollisionContext, so the board zone starts 0.7 m
  under the floor and reaches the doorway sills (the first version started
  at the floor, and riders fell through before boarding).
- The cars are placed by script each frame (not by a Velocity): check that
  carried riders don't jitter, especially when several fixed steps run in
  one frame.
- Avatars fit: 3 m wide, 2.45 m from floor to ceiling, 2.1 m doorways.
- The station stop lines the doorways up with the platform (the train's
  middle stops at the straight's middle, x = 0).
- The portal glow splats fade by the player's depth into the tunnel.

## Portal view bake

The portal glow splats take their colours from the real view out of each
portal: `bake_subway_portal_views`
(`src/engine/graphics/vulkano_subway_portal_bake.rs`, test-only) loads the
scene offscreen with XR off and the glow at zero, renders from the track 14 m
inside each portal looking out, averages the image into 16 x 16 cells, and
writes one splat per cell whose ray goes through the opening (on a plane 2 m
inside the cliff, sized to overlap) to
`assets/components/towns/subway_portal_view.mms`. Until that file is baked
(`baked = false`), the scene scatters sky, grass and blossom colours.

    cargo test --release --lib bake_subway_portal_views -- --ignored --nocapture

Settings: `SUBWAY_BAKE_SIZE` (192 px), `SUBWAY_BAKE_GRID` (16),
`SUBWAY_BAKE_FOV` (40 degrees), `SUBWAY_BAKE_DISTANCE` (14 m),
`SUBWAY_BAKE_PNG_DIR` (target/subway-portal-bake: the captures, to check).
It flips the rows if the sky comes out at the bottom. Re-bake after changing
what's outside the portals.

## Follow-ups

- Live render-to-texture (a capture camera MMS can use) instead of the bake,
  later. MMS has no general render-to-texture: only Mirror captures.

- The upper line dead-ends both ways; connect it (or run a shuttle on it).
- Two players (done, unbuilt): `network/peer_players.mms` (the players,
  from Minimal Town's channels), the train (host runs it, peer follows) and
  the pickups (`sakura_pickup_fleet`). Not yet: the control room's state
  (monitor cameras, captures, turret arm/scan/aim, who has the scope).
  Minimal Town could move onto `peer_players` too (it keeps its own copy
  with health and the arena wired in).
- Line lights: the fixtures light the stations with point lights because
  the lighting model has no strip/line lights; a line light would match the
  tube's length.
- Doors are open doorways; sliding doors that open at the platform.
- The concrete texture is generated but the station walls use the dark
  anime grey for now.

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

Inside, a room graph (`assets/components/room_graph.mms`, an MMS mock of
the planned native [RoomGraph](room-system-distance-streaming.md)) draws
only your room and the rooms one link away: lower station, stairwell, upper
station (with its line), security corridor (with its stairs down),
security room, tiled hallway, washroom, pool hall, boiler hall, boiler
room. Your room is the one whose zone you entered last and are still in;
between zones you stay where you were. A surveillance camera's station is
held drawn while the scope looks through it and for 5 s after each capture
from it (`graph.hold` / `graph.release`). The outside isn't drawn while
you're deep inside, cameras or not. `graph.rooms()` / `graph.links()` are
there for the security room's wall map (still hand-drawn), and
`graph.distance(id)` for level of detail.

The tiled hallway now leaves the upper station's west wall (beside the
security corridor) and runs straight into the washroom across its
north-south leg, which goes on round the bend to the pool hall. The pool
hall is 19.5 m tall, its open top windows above the mountain's top (cut
round it; a roof cap draws above the grass while the hall isn't drawn).

The boiler room (`subway_loop_boiler_room.mms`): a short hall off the
security corridor's south side turns west to a doorway high in the room's
east wall, onto a railed platform with a ladder down to the floor (the
lower station's level). Dark, 15 m tall, a tank in each corner; four pipes
come in together through a gap high in the north wall, cross under the
ceiling and split to the tanks' tops.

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

### Armory ammo restock

Loose magazines, plasma cells and STA rounds have a five-minute timer at
their original slot. Loading claims the pickup and starts its timer.
Detonated loose STA rounds also start their timer. Empty pistol and STA
weapon stock use the same delay in this scene. Keep timers idle while
stocked, and use distinct round names across restocks for arming messages.
The subway scene tests cover the pickup timers. If the scene test module
grows, move combat equipment fixtures together while retaining full-scene
smoke coverage and the headless test clock.

# Subway Station map

Date: 2026-12-02

Status: first slice written, not yet built or run.

## What's there

`examples/subway-station.mms`: one train on a loop shaped like a running
track (two 60 m straights, two 30 m-radius half circles), the south half
outdoors on a grass terrace and the north half in a single-track tunnel
under a grassy mountain. The lower station is a side platform on the north
straight; behind it a stairwell (two flights, one landing) climbs to an
upper station on a straight line that crosses above the loop and
dead-ends in its tunnel both ways.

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

## Follow-ups

- The tunnel view: bake a low-resolution capture of the view out of each
  portal (the offscreen render and PNG readback in the test-only profile
  harness, `vulkano_sakura_profile.rs`, already do this) and turn its pixels
  into the portal's glow splats, a generated MMS data file of colours. MMS
  has no general render-to-texture: only Mirror captures.

- The upper line dead-ends both ways; connect it (or run a shuttle on it).
- Trains aren't networked (`train_station.mms` shows the pattern).
- Line lights: the fixtures light the stations with point lights because
  the lighting model has no strip/line lights; a line light would match the
  tube's length.
- Doors are open doorways; sliding doors that open at the platform.
- The concrete texture is generated but the station walls use the dark
  anime grey for now.

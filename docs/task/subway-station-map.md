# Subway Station map

Date: 2026-12-02

Status: first slice written, not yet built or run.

## What's there

`examples/subway-station.mms`: two trains on concentric circular tracks
(radii 38 and 50 m), the south half outdoors on a grass terrace and the
north half in a tunnel under a grassy mountain, with a lower station (island
platform) and, up a stair, an upper station on a line crossing above it.

| Piece | File |
|---|---|
| Plan and measurements | `assets/components/towns/subway_loop_layout.mms` |
| Plain, terrace, mountain, tunnel, ballast, tracks, portals, trees, hill | `assets/components/towns/subway_loop_terrain.mms` |
| Both stations, stairs, the upper line and its parked car | `assets/components/towns/subway_loop_stations.mms` |
| Train on a pivot with a station stop | `assets/components/trains/subway_loop_train.mms` |
| Car, bench, handles | `assets/components/trains/subway_car.mms`, `subway_train_bench.mms`, `subway_train_handle.mms` |
| Ceiling fixture | `assets/components/fluorescent_light.mms` |
| World-placed textures (dirt, gravel, concrete) | `assets/components/materials/ground_surfaces.mms`, `assets/shaders/anime-triplanar.frag`, `assets/textures/ground/` |

## To check first

- The car's carry deck (`Mountable.carry()` with board and stay zones, as
  the pickup bed and display car): boarding from the platform through a
  doorway, riding round, and getting off by walking out and away.
- Avatars fit: 3 m wide, 2.45 m from floor to ceiling, 2.1 m doorways.
- The station stop lines the doorways up with the platform (the train's
  middle stops at the station angle).
- The portal glow splats fade by the player's depth into the tunnel.

## Follow-ups

- The upper line dead-ends both ways; connect it (or run a shuttle on it).
- Trains aren't networked (`train_station.mms` shows the pattern).
- Line lights: the fixtures light the stations with point lights because
  the lighting model has no strip/line lights; a line light would match the
  tube's length.
- Doors are open doorways; sliding doors that open at the platform.
- The concrete texture is generated but the station walls use the dark
  anime grey for now.

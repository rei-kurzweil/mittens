# Pool tile textures

Packed for `assets/shaders/pool-tiles.frag`: RGB a tangent-space normal map,
A greyscale albedo (not opacity). Drawn by world position.

| File | Generator | Use |
|---|---|---|
| `white-tiles-surface.png` | `cargo run --release --example generate-pool-tiles` | 25 cm square white pool tiles (the pool, station walls) |
| `white-brick-tiles-surface.png` | `python3 scripts/generate_brick_tiles_texture.py` | 30 x 15 cm white tiles in a running bond, 2 across x 4 rows over 0.6 m (Line 1's station walls, `platform_brick_wall_surface`) |

`white-tiles-albedo.png`, `-normal.png` and `-roughness.png` are the pool
generator's separate source maps; `chrome-matcap.png` is the handrails'
matcap.

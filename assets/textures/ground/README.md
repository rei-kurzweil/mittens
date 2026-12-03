# Ground and structure textures

All of them tile seamlessly and are drawn by world position through
`ground_surface(kind)` in `assets/components/materials/ground_surfaces.mms`
(shader `assets/shaders/anime-triplanar.frag`), so the UVs of the boxes
they're on don't matter.

| File | Generator | Use |
|---|---|---|
| `dirt-layers.png` | `python3 scripts/generate_dirt_texture.py` | Cliff and bank faces: sinuous brown strata, colour (draw with white) |
| `gravel.png` | `python3 scripts/generate_gravel_texture.py` | Track ballast: packed grey stones, greyscale (tint with C.rgba) |
| `concrete.png` | `python3 scripts/generate_concrete_texture.py` | Station, corridor and low-rise walls: mottled grey, form seams, pores, greyscale |
| `rock.png` | `python3 scripts/generate_rock_texture.py` | Cliff faces (the back line's coast): cracked slabs lit along their tops, dark crevices, faint strata, greyscale (tint with C.rgba) |
| `siding.png` | `python3 scripts/generate_siding_texture.py` | House walls: lapped clapboards, greyscale |
| `shingles.png` | `python3 scripts/generate_shingles_texture.py` | Gable roofs: staggered shingle tabs, greyscale |

Each script's `--help` lists its options (layers, warp, stone count, gap
width, seams, pores, seed and so on); `--out` writes elsewhere for trying
settings without replacing the committed texture.

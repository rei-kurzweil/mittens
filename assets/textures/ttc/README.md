# TTC train textures

Seamless, greyscale (tint with the material's colour), laid by UV on the
train parts in `assets/components/ttc/` (`ttc_materials.mms`).

| File | Generator | Use |
|---|---|---|
| `brushed-metal.png` | `python3 scripts/generate_brushed_metal_texture.py` | The car's outside: fine streaks along U, subtle |
| `grip-floor.png` | `python3 scripts/generate_grip_floor_texture.py` | The car floor's grippy sheet: faint specks over soft mottling, tinted medium-dark grey, repeating every metre (`car_floor.mms`) |

Each script's `--help` lists its options; `--out` writes elsewhere to try
settings without replacing the committed texture.

#!/usr/bin/env python3
"""Seamless large floor tiles: a 3 x 3 block of square tiles with soft noise.

The subway platform's pedestrian floor. Each tile is three times the pool
tiles' 25 cm (so 75 cm; the image, three tiles a side, repeats every
2.25 m) with a thin, slightly darker grout line, a small tile-to-tile shift
in lightness, and soft cloudy noise across it, so the repeat is hard to
spot. No normal map: it's drawn flat (platform_floor_surface in
assets/components/materials/subway_platform_surfaces.mms, on
assets/shaders/anime-triplanar.frag). Greyscale: tint it with the
material's colour (C.rgba multiplies it).

    python3 scripts/generate_floor_tiles_texture.py
    python3 scripts/generate_floor_tiles_texture.py --noise 0.08 --out /tmp/floor.png

Opposite edges match.
"""
import argparse
import math
import random

import numpy as np
from PIL import Image


def periodic_noise(size, rng, octaves, exponent, base=1):
    """Smooth periodic noise in [-1, 1]."""
    y, x = np.mgrid[0:size, 0:size] / size
    total = np.zeros((size, size))
    for octave in range(octaves):
        f = base * (2 ** octave)
        for _ in range(4):
            fx, fy = rng.randint(-f, f), rng.randint(-f, f)
            if fx == 0 and fy == 0:
                fy = f
            phase = rng.random() * math.tau
            total += np.sin(math.tau * (fx * x + fy * y) + phase) / (f ** exponent)
    return total / max(np.abs(total).max(), 1e-6)


def generate(args):
    rng = random.Random(args.seed)
    size = args.size
    tiles = args.tiles
    y, x = (np.mgrid[0:size, 0:size] + 0.5) / size
    ix = np.floor(x * tiles).astype(int)
    iy = np.floor(y * tiles).astype(int)
    shades = np.array([[rng.uniform(-args.spread, args.spread) for _ in range(tiles)] for _ in range(tiles)])
    value = args.base + shades[iy, ix]
    # Soft clouds over everything, a finer mottle on top.
    value = value + args.noise * periodic_noise(size, rng, 4, 1.1, base=2)
    value = value + args.mottle * periodic_noise(size, rng, 3, 0.8, base=24)
    # Grout: a soft dark line on every tile edge (the image edges included,
    # half on each side, so repeats join).
    px = size / tiles
    ex = np.minimum((x * tiles) % 1.0, 1.0 - (x * tiles) % 1.0) * px
    ey = np.minimum((y * tiles) % 1.0, 1.0 - (y * tiles) % 1.0) * px
    edge = np.minimum(ex, ey)
    grout = np.exp(-(edge / args.grout_width) ** 2)
    value = value * (1.0 - args.grout * grout)
    gray = (np.clip(value, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.stack([gray] * 3, axis=-1), "RGB").save(args.out)
    print(f"wrote {args.out}: {tiles}x{tiles} tiles, {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ground/floor-tiles.png")
    parser.add_argument("--size", type=int, default=768)
    parser.add_argument("--seed", type=int, default=11)
    parser.add_argument("--tiles", type=int, default=3, help="tiles per side")
    parser.add_argument("--base", type=float, default=0.86, help="average lightness")
    parser.add_argument("--spread", type=float, default=0.025, help="tile-to-tile lightness")
    parser.add_argument("--noise", type=float, default=0.05, help="soft cloudy noise")
    parser.add_argument("--mottle", type=float, default=0.015, help="fine mottle")
    parser.add_argument("--grout", type=float, default=0.35, help="how dark the grout is")
    parser.add_argument("--grout-width", type=float, default=1.6, help="grout half-width, pixels")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

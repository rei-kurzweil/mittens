#!/usr/bin/env python3
"""Seamless track ballast: packed grey stones with dark gaps between them.

Stones are the cells of a wrapped Voronoi diagram (jittered grid seeds, so
they're evenly packed). Each stone gets its own grey (`--spread`), is shaded
lighter toward its middle and darker at its rim like a rounded top, and the
narrow strip where two cells meet becomes a dark gap. Perlin-like periodic
noise adds dirt patches and grain.

The image is greyscale: tint it with the material's colour (C.rgba
multiplies the texture).

    python3 scripts/generate_gravel_texture.py
    python3 scripts/generate_gravel_texture.py --stones 40 --gap 0.12 --out /tmp/gravel.png

Opposite edges match: distances wrap around the tile.
"""
import argparse
import math
import random

import numpy as np
from PIL import Image


def periodic_noise(size, rng, octaves, exponent, base=1):
    """Smooth periodic noise in [-1, 1] from integer-frequency waves."""
    y, x = np.mgrid[0:size, 0:size] / size
    total = np.zeros((size, size))
    for octave in range(octaves):
        f = base * (2 ** octave)
        for _ in range(4):
            fx, fy = rng.randint(-f, f), rng.randint(-f, f)
            if fx == 0 and fy == 0:
                fx = f
            phase = rng.random() * math.tau
            total += np.sin(math.tau * (fx * x + fy * y) + phase) / (f ** exponent)
    return total / max(np.abs(total).max(), 1e-6)


def generate(args):
    rng = random.Random(args.seed)
    size = args.size
    n = args.stones
    # One jittered seed per grid cell, so stones are evenly sized.
    seeds = []
    for gy in range(n):
        for gx in range(n):
            seeds.append(((gx + rng.uniform(0.1, 0.9)) / n, (gy + rng.uniform(0.1, 0.9)) / n))
    seeds = np.array(seeds)
    shades = np.array([1.0 + rng.uniform(-args.spread, args.spread) for _ in seeds])
    y, x = np.mgrid[0:size, 0:size] / size
    nearest = np.full((size, size), np.inf)
    second = np.full((size, size), np.inf)
    owner = np.zeros((size, size), dtype=np.int64)
    # Only the seeds near each pixel matter: test the 3x3 grid cells around it
    # (with wrap), one shift at a time.
    cell_x = np.floor(x * n).astype(np.int64)
    cell_y = np.floor(y * n).astype(np.int64)
    for oy in (-1, 0, 1):
        for ox in (-1, 0, 1):
            gx = (cell_x + ox) % n
            gy = (cell_y + oy) % n
            index = gy * n + gx
            sx = seeds[index, 0]
            sy = seeds[index, 1]
            dx = np.abs(x - sx)
            dy = np.abs(y - sy)
            dx = np.minimum(dx, 1.0 - dx)
            dy = np.minimum(dy, 1.0 - dy)
            d = np.sqrt(dx * dx + dy * dy) * n
            closer = d < nearest
            second = np.where(closer, nearest, np.minimum(second, d))
            owner = np.where(closer, index, owner)
            nearest = np.where(closer, d, nearest)
    # Rounded tops: lighter in the middle of a stone, darker toward its rim.
    edge = second - nearest
    dome = np.clip(edge / 0.6, 0.0, 1.0) ** 0.5
    stone = shades[owner] * (args.rim + (1.0 - args.rim) * dome)
    gap = np.clip(edge / args.gap, 0.0, 1.0)
    value = args.base * (args.gap_shade + (stone - args.gap_shade) * gap)
    dirt = periodic_noise(size, rng, 3, 1.5, base=2)
    grain = periodic_noise(size, rng, 3, 0.5, base=48)
    value = value * (1.0 + args.dirt * dirt + args.grain * grain)
    gray = (np.clip(value, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.stack([gray] * 3, axis=-1), "RGB").save(args.out)
    print(f"wrote {args.out}: {n * n} stones, {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ground/gravel.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=5)
    parser.add_argument("--stones", type=int, default=24, help="stones across the tile")
    parser.add_argument("--base", type=float, default=0.72, help="average stone lightness")
    parser.add_argument("--spread", type=float, default=0.18, help="per-stone lightness spread")
    parser.add_argument("--rim", type=float, default=0.72, help="stone rim lightness, relative")
    parser.add_argument("--gap", type=float, default=0.10, help="gap width, in stone sizes")
    parser.add_argument("--gap-shade", type=float, default=0.25, help="gap lightness, relative")
    parser.add_argument("--dirt", type=float, default=0.08, help="dirt patch shading")
    parser.add_argument("--grain", type=float, default=0.04, help="fine grain shading")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

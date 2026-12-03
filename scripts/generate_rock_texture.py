#!/usr/bin/env python3
"""Seamless cartoon rock: cracked, layered stone for cliff faces.

Broad strata (faint horizontal bands that waver), a cell pattern of slabs
with dark cracks between them, each slab a little lighter or darker and
shaded toward its lower edge, and fine grit. Greyscale: tint it with the
material's colour (C.rgba multiplies it). Drawn by world position on cliffs
(ground_surface("rock")).

    python3 scripts/generate_rock_texture.py
    python3 scripts/generate_rock_texture.py --cells 14 --out /tmp/rock.png

Opposite edges match.
"""
import argparse
import math
import random

import numpy as np
from PIL import Image


def periodic_noise(size, rng, octaves, exponent, base=1, stretch=1):
    """Smooth periodic noise in [-1, 1]; stretch > 1 elongates it along x."""
    y, x = np.mgrid[0:size, 0:size] / size
    total = np.zeros((size, size))
    for octave in range(octaves):
        f = base * (2 ** octave)
        for _ in range(4):
            fx, fy = rng.randint(-f, f), rng.randint(-f * stretch, f * stretch)
            if fx == 0 and fy == 0:
                fy = f
            phase = rng.random() * math.tau
            total += np.sin(math.tau * (fx * x + fy * y) + phase) / (f ** exponent)
    return total / max(np.abs(total).max(), 1e-6)


def worley(size, rng, cells, squash):
    """Distances to the nearest and second nearest of `cells` points (tiled),
    the points squashed vertically so slabs come out wider than tall; each
    pixel's nearest point's index, and its height above that point."""
    points = np.array([[rng.random(), rng.random()] for _ in range(cells)])
    y, x = np.mgrid[0:size, 0:size] / size
    first = np.full((size, size), 9.0)
    second = np.full((size, size), 9.0)
    nearest = np.zeros((size, size), dtype=int)
    above = np.zeros((size, size))
    for i, (px, py) in enumerate(points):
        for ox in (-1.0, 0.0, 1.0):
            for oy in (-1.0, 0.0, 1.0):
                dx = x - (px + ox)
                dy = (y - (py + oy)) * squash
                d = np.sqrt(dx * dx + dy * dy)
                closer = d < first
                second = np.where(closer, first, np.minimum(second, d))
                nearest = np.where(closer, i, nearest)
                above = np.where(closer, (py + oy) - y, above)
                first = np.where(closer, d, first)
    return first, second, nearest, above


def generate(args):
    rng = random.Random(args.seed)
    size = args.size
    y = np.mgrid[0:size, 0:size][0] / size
    first, second, nearest, above = worley(size, rng, args.cells, args.squash)
    # Cracks where two slabs meet; each slab its own shade, lit at its top
    # (image up) and darker toward its bottom, like a ledge in sun.
    crack = np.clip((second - first) * size / args.crack_px, 0.0, 1.0) ** 0.7
    shades = np.array([1.0 + rng.uniform(-args.spread, args.spread) for _ in range(args.cells)])
    ledge = np.clip(0.5 + above * args.cells ** 0.5 * 1.6, 0.0, 1.0)
    slab = shades[nearest] * (1.0 - args.shade * ledge)
    # Strata: soft horizontal bands, wavering.
    waver = periodic_noise(size, rng, 3, 1.0, base=1, stretch=1) * 0.04
    strata = 1.0 + args.strata * np.sin(math.tau * args.bands * (y + waver))
    grit = periodic_noise(size, rng, 5, 0.6, base=4)
    value = args.base * slab * strata * (args.crevice + (1.0 - args.crevice) * crack) * (1.0 + args.grit * grit)
    gray = (np.clip(value, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.stack([gray] * 3, axis=-1), "RGB").save(args.out)
    print(f"wrote {args.out}: {args.cells} slabs, {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ground/rock.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=11)
    parser.add_argument("--cells", type=int, default=18, help="slabs per tile")
    parser.add_argument("--squash", type=float, default=1.8, help="slabs this much wider than tall")
    parser.add_argument("--crack-px", type=float, default=10.0, help="crack width in pixels")
    parser.add_argument("--crevice", type=float, default=0.22, help="brightness at the bottom of a crack")
    parser.add_argument("--base", type=float, default=0.84)
    parser.add_argument("--spread", type=float, default=0.16, help="slab lightness variation")
    parser.add_argument("--shade", type=float, default=0.38, help="darkening toward a slab's bottom")
    parser.add_argument("--strata", type=float, default=0.06)
    parser.add_argument("--bands", type=int, default=6)
    parser.add_argument("--grit", type=float, default=0.10)
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

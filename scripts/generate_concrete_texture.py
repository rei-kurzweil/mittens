#!/usr/bin/env python3
"""Seamless cast concrete: soft grey mottling, faint form-board seams and
small dark pores.

Large, faint periodic noise mottles the surface; horizontal seams every
1/`--boards` of the tile mark the formwork; pores are small dark specks.
Greyscale: tint it with the material's colour (C.rgba multiplies it).

    python3 scripts/generate_concrete_texture.py
    python3 scripts/generate_concrete_texture.py --boards 3 --pores 900 --out /tmp/concrete.png

Opposite edges match.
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
    y, x = np.mgrid[0:size, 0:size] / size
    value = args.base * (1.0 + args.mottle * periodic_noise(size, rng, 5, 1.2, base=1)
                         + args.grain * periodic_noise(size, rng, 3, 0.5, base=64))
    # Form-board seams: a thin darker line, slightly wavy.
    wave = periodic_noise(size, rng, 2, 1.0, base=2) * 0.004
    phase = ((y + wave) * args.boards) % 1.0
    seam = np.exp(-((np.minimum(phase, 1.0 - phase) * size / args.boards) / 1.2) ** 2)
    value = value * (1.0 - args.seam * seam)
    # Pores: small dark round specks, wrapped at the edges.
    for _ in range(args.pores):
        cx, cy = rng.random(), rng.random()
        r = rng.uniform(0.6, 2.2) / size
        dx = np.abs(x - cx)
        dy = np.abs(y - cy)
        dx = np.minimum(dx, 1.0 - dx)
        dy = np.minimum(dy, 1.0 - dy)
        near = (dx < 4 * r) & (dy < 4 * r)
        if not near.any():
            continue
        d2 = (dx[near] ** 2 + dy[near] ** 2) / (r * r)
        value[near] *= 1.0 - 0.18 * np.exp(-d2)
    gray = (np.clip(value, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.stack([gray] * 3, axis=-1), "RGB").save(args.out)
    print(f"wrote {args.out}: {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ground/concrete.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=9)
    parser.add_argument("--base", type=float, default=0.80, help="average lightness")
    parser.add_argument("--mottle", type=float, default=0.09, help="large soft variation")
    parser.add_argument("--grain", type=float, default=0.05, help="fine grain")
    parser.add_argument("--boards", type=int, default=2, help="form-board seams per tile")
    parser.add_argument("--seam", type=float, default=0.08, help="seam darkening")
    parser.add_argument("--pores", type=int, default=250, help="dark specks per tile")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

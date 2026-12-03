#!/usr/bin/env python3
"""Seamless clapboard siding: horizontal boards, each lapping the one below.

Each board is lighter at its top and shades toward its bottom edge, with a
dark line where it overlaps the next; boards differ a little in lightness,
and faint wavy grain runs along them. Greyscale: tint it with the material's
colour (C.rgba multiplies it). Drawn by world position on house walls
(ground_surface("siding")).

    python3 scripts/generate_siding_texture.py
    python3 scripts/generate_siding_texture.py --boards 10 --out /tmp/siding.png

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


def generate(args):
    rng = random.Random(args.seed)
    size = args.size
    y = np.mgrid[0:size, 0:size][0] / size
    band = (y * args.boards) % 1.0
    index = np.floor(y * args.boards).astype(int)
    shades = np.array([1.0 + rng.uniform(-args.spread, args.spread) for _ in range(args.boards)])
    # Light at the top of a board (band 0), shading to its lapped bottom.
    value = args.base * shades[index] * (1.0 - args.shade * band ** 2)
    edge = np.exp(-((1.0 - band) * size / args.boards / 1.5) ** 2)
    value = value * (1.0 - 0.45 * edge)
    grain = periodic_noise(size, rng, 4, 1.0, base=2, stretch=8)
    value = value * (1.0 + args.grain * grain)
    gray = (np.clip(value, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.stack([gray] * 3, axis=-1), "RGB").save(args.out)
    print(f"wrote {args.out}: {args.boards} boards, {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ground/siding.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=3)
    parser.add_argument("--boards", type=int, default=8, help="boards per tile")
    parser.add_argument("--base", type=float, default=0.9, help="average lightness")
    parser.add_argument("--spread", type=float, default=0.05, help="board-to-board lightness")
    parser.add_argument("--shade", type=float, default=0.18, help="shading down each board")
    parser.add_argument("--grain", type=float, default=0.04, help="wood grain")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

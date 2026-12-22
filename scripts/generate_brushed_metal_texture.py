#!/usr/bin/env python3
"""Seamless brushed metal: fine streaks running along the image's width.

Each row of pixels is one brush line: a slightly different lightness, with
long soft variation along it and a few faint scratches. Subtle by default
(a few percent either side of the base), greyscale: tint it with the
material's colour. Drawn by UV on the subway car's shell
(assets/components/ttc/ttc_materials.mms, brushed_metal_surface), so the
streaks run along whatever a face's U runs along.

    python3 scripts/generate_brushed_metal_texture.py
    python3 scripts/generate_brushed_metal_texture.py --streaks 0.05 --out /tmp/brushed.png

Opposite edges match.
"""
import argparse
import math
import random

import numpy as np
from PIL import Image


def generate(args):
    rng = np.random.default_rng(args.seed)
    size = args.size
    # One lightness per row (a brush line), smoothed a little across rows
    # (wrapping, so the top and bottom match).
    rows = rng.normal(0.0, 1.0, size)
    kernel = np.exp(-np.linspace(-2, 2, 5) ** 2)
    kernel /= kernel.sum()
    rows = sum(np.roll(rows, k - 2) * kernel[k] for k in range(5))
    rows /= max(np.abs(rows).max(), 1e-6)
    value = np.full((size, size), args.base) + args.streaks * rows[:, None]
    # Long soft variation along each line (periodic in x, a phase per row).
    x = np.arange(size) / size
    rand = random.Random(args.seed)
    for _ in range(args.waves):
        f = rand.randint(1, 4)
        phase = rng.uniform(0, math.tau, size)[:, None]
        value += args.variation * np.sin(math.tau * f * x[None, :] + phase) / args.waves
    # A few faint long scratches: brighter thin lines.
    for _ in range(args.scratches):
        y = rand.randrange(size)
        start = rand.random()
        length = rand.uniform(0.2, 0.7)
        t = (x - start) % 1.0
        mask = np.clip(1.0 - np.abs(t - length / 2.0) / (length / 2.0), 0.0, 1.0)
        value[y, :] += args.scratch * mask
    gray = (np.clip(value, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.stack([gray] * 3, axis=-1), "RGB").save(args.out)
    print(f"wrote {args.out}: {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ttc/brushed-metal.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=7)
    parser.add_argument("--base", type=float, default=0.86, help="average lightness")
    parser.add_argument("--streaks", type=float, default=0.035, help="row-to-row streaks")
    parser.add_argument("--variation", type=float, default=0.02, help="soft variation along the lines")
    parser.add_argument("--waves", type=int, default=3)
    parser.add_argument("--scratches", type=int, default=24)
    parser.add_argument("--scratch", type=float, default=0.05, help="scratch brightness")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Seamless grippy floor: a faint speckle of fine grains over soft mottling.

The subway car floor's anti-slip surface: mostly even, with small light
and dark grains and a little soft cloudiness, so it reads as a rubbery,
grippy sheet up close without patterning from afar. Greyscale around
`--base`; tint it medium-dark grey with the material's colour. Drawn by
UV (assets/components/ttc/car_floor.mms repeats it every metre).

    python3 scripts/generate_grip_floor_texture.py
    python3 scripts/generate_grip_floor_texture.py --grains 0.08 --out /tmp/grip.png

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
    grain_rng = np.random.default_rng(args.seed)
    size = args.size
    value = np.full((size, size), args.base)
    value += args.mottle * periodic_noise(size, rng, 3, 1.0, base=2)
    # Grains: per-pixel noise blurred by a pixel (wrapping), so they're
    # soft specks rather than single-pixel sparkle.
    grains = grain_rng.normal(0.0, 1.0, (size, size))
    grains = (grains + np.roll(grains, 1, 0) + np.roll(grains, 1, 1) + np.roll(np.roll(grains, 1, 0), 1, 1)) / 4.0
    grains /= max(np.abs(grains).max(), 1e-6)
    value += args.grains * grains
    gray = (np.clip(value, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.stack([gray] * 3, axis=-1), "RGB").save(args.out)
    print(f"wrote {args.out}: {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ttc/grip-floor.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=13)
    parser.add_argument("--base", type=float, default=0.80, help="average lightness")
    parser.add_argument("--mottle", type=float, default=0.03, help="soft cloudiness")
    parser.add_argument("--grains", type=float, default=0.06, help="speck contrast")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

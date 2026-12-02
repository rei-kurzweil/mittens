#!/usr/bin/env python3
"""Seamless layered dirt: sinuous bands of brown, like a cut bank's strata.

Bands run across the image (along X), each its own brown: a little lighter or
darker, a little more or less saturated. Their boundaries wander up and down
on smooth periodic noise (`--warp`, `--wiggle`), so layers swell, thin and
bend instead of lying ruled. Brown noise (1/f^2, many octaves) grains every
band, and a second, finer warp roughens the edges between them.

The image is colour (not tinted by the material): sample it with C.rgba
white. Use it on cliff faces with the texture's V running up the face.

    python3 scripts/generate_dirt_texture.py
    python3 scripts/generate_dirt_texture.py --layers 14 --warp 0.06 --seed 3 \
        --out /tmp/dirt.png

Opposite edges match: every wave has an integer number of periods across.
"""
import argparse
import colorsys
import math
import random

import numpy as np
from PIL import Image


def periodic_noise(size, rng, octaves, exponent, base=1):
    """Smooth periodic noise in [-1, 1]: integer-frequency waves with
    amplitude 1/f^exponent (exponent 2 is brown noise)."""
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


def band_colors(rng, count, args):
    """One RGB per band around the base brown."""
    h, l, s = colorsys.rgb_to_hls(*args.brown)
    colors = []
    for _ in range(count):
        lightness = l * (1.0 + rng.uniform(-args.light, args.light))
        saturation = s * (1.0 + rng.uniform(-args.saturation, args.saturation))
        hue = h + rng.uniform(-0.012, 0.012)
        colors.append(colorsys.hls_to_rgb(hue % 1.0, min(max(lightness, 0.0), 1.0),
                                          min(max(saturation, 0.0), 1.0)))
    return np.array(colors)


def generate(args):
    rng = random.Random(args.seed)
    size = args.size
    y, x = np.mgrid[0:size, 0:size] / size
    # Large bends (the layers' course) and fine ones (ragged edges).
    bend = periodic_noise(size, rng, 3, 1.5, base=1) * args.warp
    wiggle = periodic_noise(size, rng, 4, 1.0, base=8) * args.wiggle
    # Band thicknesses vary: a smooth, monotonic remap of height with an
    # integer number of layers keeps the top and bottom edges matching.
    thickness = np.array([rng.uniform(0.4, 1.6) for _ in range(args.layers)])
    edges = np.concatenate([[0.0], np.cumsum(thickness / thickness.sum())])
    height = (y + bend + wiggle) % 1.0
    index = np.clip(np.searchsorted(edges, height, side="right") - 1, 0, args.layers - 1)
    colors = band_colors(rng, args.layers, args)
    image = colors[index]
    # Soften band edges a little: blend toward the next band's colour near it.
    upper = edges[index + 1]
    lower = edges[index]
    span = np.maximum(upper - lower, 1e-6)
    near_top = np.clip(1.0 - (upper - height) / (span * 0.18), 0.0, 1.0)[..., None]
    image = image * (1.0 - 0.35 * near_top) + colors[(index + 1) % args.layers] * (0.35 * near_top)
    # Brown-noise grain over everything, then a finer speckle.
    grain = periodic_noise(size, rng, 7, 2.0, base=2)
    speckle = periodic_noise(size, rng, 3, 0.5, base=64)
    shade = 1.0 + args.grain * grain + args.speckle * speckle
    image = np.clip(image * shade[..., None], 0.0, 1.0)
    out = (image * 255 + 0.5).astype(np.uint8)
    Image.fromarray(out, "RGB").save(args.out)
    print(f"wrote {args.out}: {args.layers} layers, {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ground/dirt-layers.png")
    parser.add_argument("--size", type=int, default=1024)
    parser.add_argument("--seed", type=int, default=11)
    parser.add_argument("--layers", type=int, default=11, help="bands per tile")
    parser.add_argument("--brown", type=float, nargs=3, default=[0.46, 0.33, 0.22],
                        help="base brown, sRGB 0..1")
    parser.add_argument("--light", type=float, default=0.22, help="band lightness spread (fraction)")
    parser.add_argument("--saturation", type=float, default=0.25, help="band saturation spread (fraction)")
    parser.add_argument("--warp", type=float, default=0.05, help="how far layers bend (tile heights)")
    parser.add_argument("--wiggle", type=float, default=0.008, help="edge roughness (tile heights)")
    parser.add_argument("--grain", type=float, default=0.10, help="brown-noise shading")
    parser.add_argument("--speckle", type=float, default=0.05, help="fine speckle shading")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Seamless chain-link fence: galvanised wires woven into diamonds.

Each wire runs on one diagonal and bends over and under the ones it crosses;
where it's the lower one a dark contact shadow sits beside the upper. Wires are
shaded as round. Alpha is the wires' coverage, and the colour under the holes is
the wires' own average, so the mip levels thin to grey without dark fringes.
Drawn by assets/shaders/chain-link.frag.

    python3 scripts/generate_chain_link_texture.py
    python3 scripts/generate_chain_link_texture.py --diamonds 4 --wire 0.07 --out /tmp/fence.png

Opposite edges match.
"""
import argparse

import numpy as np
from PIL import Image

OVERSAMPLE = 3


def smoothstep(low, high, value):
    t = np.clip((value - low) / (high - low), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--diamonds", type=int, default=4, help="diamonds across the tile")
    parser.add_argument("--wire", type=float, default=0.07, help="wire thickness, as a part of a diamond's width")
    parser.add_argument("--out", default="assets/textures/fences/chain-link.png")
    args = parser.parse_args()

    n = args.size * OVERSAMPLE
    y, x = (np.mgrid[0:n, 0:n] + 0.5) / n * args.diamonds
    # Two families of parallel diagonals, one diamond apart along x.
    along = [x + y, x - y]
    radius = args.wire / 2.0
    color = np.zeros((n, n))
    height = np.full((n, n), -9.0)
    cover = np.zeros((n, n))
    for family in (0, 1):
        across = along[1 - family]
        line = np.round(across)
        # Metres (in diamonds) from the wire's middle, square to it.
        off = (across - line) / np.sqrt(2.0)
        t = off / radius
        on = np.abs(t) < 1.0
        # Over one crossing and under the next, the next wire the other way.
        # Crossings are where the other family's coordinate is whole.
        bend = np.cos(np.pi * (along[family] + line)) * (1.0 if family == 0 else -1.0)
        top = 0.9 * bend + np.sqrt(np.clip(1.0 - t * t, 0.0, 1.0))
        # Lit from the upper left; a narrow highlight along the wire.
        side = t if family == 0 else -t
        shade = 0.66 + 0.22 * np.sqrt(np.clip(1.0 - t * t, 0.0, 1.0)) - 0.16 * side
        shade += 0.20 * np.exp(-((side + 0.35) / 0.22) ** 2)
        # Darker where it goes under.
        near = np.abs(along[family] - np.round(along[family])) / (args.wire * 1.6)
        shade *= 1.0 - 0.45 * np.clip(-bend, 0.0, 1.0) * (1.0 - smoothstep(0.4, 1.0, near))
        higher = on & (top > height)
        color = np.where(higher, shade, color)
        height = np.where(higher, top, height)
        cover = np.maximum(cover, on)

    def reduce(image):
        return image.reshape(args.size, OVERSAMPLE, args.size, OVERSAMPLE).mean(axis=(1, 3))

    alpha = reduce(cover)
    lit = reduce(color * cover)
    mean = lit.sum() / alpha.sum()
    grey = np.where(alpha > 1e-4, lit / np.maximum(alpha, 1e-4), mean)
    tint = np.array([0.97, 0.99, 1.0])
    rgb = np.clip(grey[..., None] * tint, 0.0, 1.0)
    pixels = np.concatenate([rgb, alpha[..., None]], axis=-1)
    Image.fromarray((pixels * 255.0 + 0.5).astype(np.uint8), "RGBA").save(args.out)
    print(f"{args.out}: {args.size} px, wires cover {alpha.mean():.1%}")


if __name__ == "__main__":
    main()

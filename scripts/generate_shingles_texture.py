#!/usr/bin/env python3
"""Seamless roof shingles: rows of tabs, each row offset by half a tab.

Each tab is a little lighter or darker than its neighbours and shades toward
its bottom edge, with a dark shadow line under it and thin gaps between tabs.
Greyscale: tint it with the material's colour. Drawn by world position on
gable roofs (ground_surface("shingles")).

    python3 scripts/generate_shingles_texture.py
    python3 scripts/generate_shingles_texture.py --rows 8 --tabs 6 --out /tmp/shingles.png

Opposite edges match (rows and tabs are whole numbers per tile; odd rows
shift by half a tab).
"""
import argparse
import random

import numpy as np
from PIL import Image


def generate(args):
    rng = random.Random(args.seed)
    size = args.size
    y, x = np.mgrid[0:size, 0:size] / size
    row = np.floor(y * args.rows).astype(int)
    v = (y * args.rows) % 1.0
    shift = (row % 2) * 0.5
    u_cells = x * args.tabs + shift
    tab = np.floor(u_cells).astype(int) % args.tabs
    u = u_cells % 1.0
    shades = np.array([[1.0 + rng.uniform(-args.spread, args.spread) for _ in range(args.tabs)] for _ in range(args.rows)])
    value = args.base * shades[row, tab] * (1.0 - args.shade * v)
    px_row = size / args.rows
    px_tab = size / args.tabs
    under = np.exp(-((1.0 - v) * px_row / 2.0) ** 2)
    gap = np.exp(-(np.minimum(u, 1.0 - u) * px_tab / 1.2) ** 2)
    value = value * (1.0 - 0.55 * under) * (1.0 - 0.4 * gap)
    gray = (np.clip(value, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.stack([gray] * 3, axis=-1), "RGB").save(args.out)
    print(f"wrote {args.out}: {args.rows} rows of {args.tabs} tabs, {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ground/shingles.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=4)
    parser.add_argument("--rows", type=int, default=6, help="rows per tile")
    parser.add_argument("--tabs", type=int, default=5, help="tabs per row per tile")
    parser.add_argument("--base", type=float, default=0.85, help="average lightness")
    parser.add_argument("--spread", type=float, default=0.12, help="tab-to-tab lightness")
    parser.add_argument("--shade", type=float, default=0.22, help="shading down each tab")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

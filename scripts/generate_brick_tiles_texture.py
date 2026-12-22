#!/usr/bin/env python3
"""Seamless 2 x 1 "brick" pool tiles: white glazed tiles twice as wide as
tall, every other row offset by half a tile, with thin grout.

Still pool tiles, not clay bricks: the same bevelled, glossy white tiles as
assets/textures/pool/white-tiles-surface.png (examples/generate-pool-tiles.rs),
laid as a running bond. One packed RGBA image in that layout (the pool tile
shader, assets/shaders/pool-tiles.frag): RGB a tangent-space normal map of
the bevels, A greyscale albedo (grout darker). The image holds `--across`
tiles by `--rows` rows; at the defaults (2 x 4 tiles of 30 x 15 cm) it
covers 0.6 m square, the material's tile_size
(subway_platform_surfaces.mms, platform_brick_wall_surface).

    python3 scripts/generate_brick_tiles_texture.py
    python3 scripts/generate_brick_tiles_texture.py --grout 0.003 --out /tmp/bricks.png

Opposite edges match.
"""
import argparse

import numpy as np
from PIL import Image


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def generate(args):
    size = args.size
    span = args.across * args.tile_width  # metres the image covers (square)
    metres_per_px = span / size
    y, x = (np.mgrid[0:size, 0:size] + 0.5) * metres_per_px
    tile_height = span / args.rows
    row = np.floor(y / tile_height)
    # Odd rows shift half a tile along.
    shifted = x + (row % 2) * args.tile_width / 2.0
    across = shifted % args.tile_width
    down = y % tile_height
    edge = np.minimum(np.minimum(across, args.tile_width - across), np.minimum(down, tile_height - down))
    # Flat glaze from the bevel in; grout down to the edges.
    height = smoothstep(args.grout, args.grout + args.bevel, edge)
    h = height * args.depth
    dx = (np.roll(h, -1, axis=1) - np.roll(h, 1, axis=1)) / (2.0 * metres_per_px)
    dy = (np.roll(h, -1, axis=0) - np.roll(h, 1, axis=0)) / (2.0 * metres_per_px)
    length = np.sqrt(dx * dx + dy * dy + 1.0)
    normal = np.stack([0.5 - 0.5 * dx / length, 0.5 - 0.5 * dy / length, 0.5 + 0.5 / length], axis=-1)
    rng = np.random.default_rng(args.seed)
    grain = rng.uniform(-0.5, 0.5, (size, size)) * 0.006 * height
    albedo = 0.74 + 0.21 * height + grain
    rgba = np.concatenate([normal, albedo[..., None]], axis=-1)
    Image.fromarray((np.clip(rgba, 0.0, 1.0) * 255 + 0.5).astype(np.uint8), "RGBA").save(args.out)
    print(f"wrote {args.out}: {args.across} x {args.rows} tiles over {span:.2f} m, {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/pool/white-brick-tiles-surface.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=3)
    parser.add_argument("--tile-width", type=float, default=0.30, help="tile width, metres (height is half)")
    parser.add_argument("--across", type=int, default=2, help="tiles across the image")
    parser.add_argument("--rows", type=int, default=4, help="rows down the image (rows * tile height = span)")
    parser.add_argument("--grout", type=float, default=0.0025, help="grout half-width, metres")
    parser.add_argument("--bevel", type=float, default=0.0065, help="bevel width, metres")
    parser.add_argument("--depth", type=float, default=0.001, help="bevel depth, metres")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

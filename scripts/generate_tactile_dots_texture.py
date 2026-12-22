#!/usr/bin/env python3
"""Seamless tactile warning strip: a square grid of raised, flat-topped domes.

The platform-edge strip's anti-slip surface. One packed RGBA image in the
pool tiles' layout (assets/shaders/pool-tiles.frag): RGB is a tangent-space
normal map of the domes (so lights pick out their rims), A is greyscale
albedo, the domes a little lighter than the base. Tint it with the
material's colour (C.rgba, yellow on a platform edge). Drawn by world
position, `--domes` per side across the material's tile_size
(tactile_strip_surface in
assets/components/materials/subway_platform_surfaces.mms: 4 per 0.24 m,
a 6 cm pitch).

    python3 scripts/generate_tactile_dots_texture.py
    python3 scripts/generate_tactile_dots_texture.py --domes 5 --out /tmp/dots.png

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
    y, x = (np.mgrid[0:size, 0:size] + 0.5) / size
    # Distance to the nearest dome centre, in pitches.
    cx = (x * args.domes) % 1.0 - 0.5
    cy = (y * args.domes) % 1.0 - 0.5
    r = np.hypot(cx, cy)
    # A truncated dome: a flat top, a rounded shoulder down to the base.
    height = 1.0 - smoothstep(args.top, args.base_radius, r)
    pitch_m = args.tile / args.domes
    metres_per_px = args.tile / size
    h = height * args.height
    # Central differences with wraparound keep the normal seamless.
    dx = (np.roll(h, -1, axis=1) - np.roll(h, 1, axis=1)) / (2.0 * metres_per_px)
    dy = (np.roll(h, -1, axis=0) - np.roll(h, 1, axis=0)) / (2.0 * metres_per_px)
    length = np.sqrt(dx * dx + dy * dy + 1.0)
    normal = np.stack([0.5 - 0.5 * dx / length, 0.5 - 0.5 * dy / length, 0.5 + 0.5 / length], axis=-1)
    # Albedo: the domes' tops a little lighter, worn faintly by a hash grain.
    rng = np.random.default_rng(args.seed)
    grain = rng.uniform(-1.0, 1.0, (size, size)) * args.grain
    albedo = args.albedo + args.dome_lift * height + grain
    rgba = np.concatenate([normal, albedo[..., None]], axis=-1)
    pixels = (np.clip(rgba, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(pixels, "RGBA").save(args.out)
    print(f"wrote {args.out}: {args.domes}x{args.domes} domes, {pitch_m * 100:.1f} cm pitch at {args.tile} m, {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/ground/tactile-dots-surface.png")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--seed", type=int, default=5)
    parser.add_argument("--domes", type=int, default=4, help="domes per side of the tile")
    parser.add_argument("--tile", type=float, default=0.24, help="metres the tile covers (the material's tile_size)")
    parser.add_argument("--height", type=float, default=0.005, help="dome height, metres")
    parser.add_argument("--top", type=float, default=0.17, help="flat top radius, pitches")
    parser.add_argument("--base-radius", type=float, default=0.30, help="base radius, pitches")
    parser.add_argument("--albedo", type=float, default=0.86, help="base lightness")
    parser.add_argument("--dome-lift", type=float, default=0.08, help="extra lightness on the domes")
    parser.add_argument("--grain", type=float, default=0.012, help="per-pixel grain")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

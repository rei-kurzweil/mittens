#!/usr/bin/env python3
"""Cartoon glass matcap: fake reflections for windows (glass-matcap.frag).

Sampled by the reflected view direction (sphere-map style), so a flat pane
sweeps across it as you move: a pale sky above, a slightly darker band of
reflected ground below, and two soft diagonal highlight streaks across both.
No perspective, no scene: just a few flat shades with soft diagonal
boundaries, which reads as glass. Linear RGB, tinted by the material colour.

    python3 scripts/generate_glass_matcap.py
    python3 scripts/generate_glass_matcap.py --angle 40 --out /tmp/glass.png
"""
import argparse
import math

import numpy as np
from PIL import Image


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def generate(args):
    size = args.size
    y, x = np.mgrid[0:size, 0:size] / (size - 1) * 2.0 - 1.0
    y = -y  # image up is +y
    sky = np.array(args.sky)
    ground = np.array(args.ground)
    # The horizon: sky above, reflected ground below, a soft line between.
    horizon = smooth(-0.12, 0.05, y)[..., None]
    base = ground + (sky - ground) * horizon
    # Diagonal streaks: bands across the disc at the angle, one wide and one
    # narrow, with soft (cartoon, not blurry) edges.
    a = math.radians(args.angle)
    across = x * math.cos(a) + y * math.sin(a)
    streak = np.zeros_like(across)
    for center, width, strength in [(0.18, 0.16, 1.0), (0.52, 0.06, 0.8)]:
        d = np.abs(across - center)
        streak = np.maximum(streak, strength * (1.0 - smooth(width * 0.7, width, d)))
    highlight = np.array(args.highlight)
    color = base + (highlight - base) * (streak * args.streak)[..., None]
    # A little darker toward the rim (grazing panes go deeper).
    rim = smooth(0.75, 1.0, np.sqrt(x * x + y * y))[..., None]
    color = color * (1.0 - 0.18 * rim)
    rgb = (np.clip(color, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(rgb, "RGB").save(args.out)
    print(f"wrote {args.out}: {size}px")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/textures/glass/cartoon-glass-matcap.png")
    parser.add_argument("--size", type=int, default=256)
    parser.add_argument("--angle", type=float, default=35.0, help="streak angle (degrees from horizontal)")
    parser.add_argument("--sky", type=float, nargs=3, default=[0.66, 0.80, 0.90])
    parser.add_argument("--ground", type=float, nargs=3, default=[0.44, 0.52, 0.58])
    parser.add_argument("--highlight", type=float, nargs=3, default=[0.94, 0.97, 1.0])
    parser.add_argument("--streak", type=float, default=0.75, help="streak strength")
    generate(parser.parse_args())


if __name__ == "__main__":
    main()

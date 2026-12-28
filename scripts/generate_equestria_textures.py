#!/usr/bin/env python3
"""Regenerate the cobblestone and thatch textures for examples/equestria.mms."""
from argparse import Namespace
from pathlib import Path
from random import Random

import numpy as np
from PIL import Image

from generate_gravel_texture import generate

GROUND = Path(__file__).resolve().parents[1] / "assets/textures/ground"


def generate_thatch(output):
    """Layer curved, angled straw fibers, with transparent tips at the eave."""
    rng = Random(772)
    width, height = 256, 512
    # A warm, opaque straw bed behind the fibers, ending before the loose tips.
    canvas = np.zeros((height, width, 4), dtype=np.float32)
    canvas[:, :, :3] = (168, 116, 55)
    canvas[:, :, 3] = np.clip((429 - np.arange(height)) / 24, 0, 1)[:, None]
    for row in range(-2, 13):
        for _ in range(85):
            root = rng.uniform(0, width)
            start = row * 33 + rng.uniform(-16, 16)
            length = rng.uniform(45, 127)
            end = min(height - 3, start + length)
            if end <= 0:
                continue
            slant = rng.uniform(-34, 34)
            curve = rng.uniform(-13, 13)
            breadth = rng.uniform(0.55, 2.8)
            light = rng.uniform(-32, 27)
            gold = np.array([205 + light, 153 + light, 79 + light * 0.8])

            top = max(0, int(start))
            bottom = min(height, int(end) + 1)
            progress = np.clip((np.arange(top, bottom) + 0.5 - start) / (end - start), 0, 1)
            center = root + slant * progress + curve * progress * (1 - progress)
            radius = breadth * (1 - 0.86 * progress)
            lo, hi = int(center.min() - breadth - 2), int(center.max() + breadth + 3)
            dx = np.abs(np.arange(lo, hi)[None, :] + 0.5 - center[:, None])
            taper = np.clip((1 - progress) * 4, 0, 1)[:, None]
            coverage = np.clip(radius[:, None] + 0.5 - dx, 0, 1) * taper
            cols = np.arange(lo, hi) % width
            previous = canvas[top:bottom, cols]
            old_weight = previous[:, :, 3] * (1 - coverage)
            alpha = coverage + old_weight
            previous[:, :, :3] = np.where(
                alpha[:, :, None] > 0,
                (gold * coverage[:, :, None] + previous[:, :, :3] * old_weight[:, :, None])
                / np.maximum(alpha[:, :, None], 1e-6),
                gold,
            )
            previous[:, :, 3] = alpha
            canvas[top:bottom, cols] = previous
    Image.fromarray(np.round(canvas * [1, 1, 1, 255]).astype(np.uint8)).save(output)


if __name__ == "__main__":
    generate(Namespace(
        out=GROUND / "cobblestone.png", size=512, seed=67, stones=7,
        base=0.79, spread=0.105, rim=0.67, gap=0.12, gap_shade=0.40,
        dirt=0.045, grain=0.033,
    ))
    generate_thatch(GROUND / "thatch.png")

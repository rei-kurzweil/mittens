# Gaussian splat cloud experiment

Use a shared billboard material and Gaussian opacity. Generate deterministic
clusters in MMS and precompute each puff's light and ambient tint with a
direction toward the sun. Compare hard silhouettes, shallow alpha at the
edge, overdraw from close viewpoints, and backlit versus overhead setups.
Point-light falloff and self-shadowing can be evaluated after the directional
preset. Keep this separate from the implicit cloud asset.

The dawn variant is [Splats of Dreams](../../examples/splats-of-dreams.mms).
Its cloud banks use the scene's sky and sun directions, with separately
authored ambient and direct-light colors. Preview it with
`MITTENS_VIEW=desktop cargo run --release -- load examples/splats-of-dreams.mms`.

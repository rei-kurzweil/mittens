# Split text layout from glyph rendering

Move wrapping, measurement, and cursor positioning into a shared layout module.
Keep glyph creation, atlas selection, and material binding together in the
rendering portion of TextSystem.

Preserve the single layout walk used by measurement and glyph creation, reuse
the material instance across a text block, and avoid per-character texture or
material resolution. Validate wrapping, cursor positions, glyph UVs, and
renderable counts before and after the split.

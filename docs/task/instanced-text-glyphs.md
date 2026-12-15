# Instanced text glyphs

## Finding

Draw censuses in Radio Morning (`benchmarks/draws-1797300385.mms` and
after, `src/engine/graphics/draw_census.rs`) put text at 57 to 70% of all
draw calls: 544 to 784 glyphs in 488 to 681 draw calls per view, about 1.15
glyphs a call. CPU draw recording was 7.5 to 8.4 ms a frame there, with the
GPU at 2.3 to 4.6 ms: the frame is bound by submitting draws, and text is
most of them.

## Why glyphs don't batch

A draw batches instances that share mesh, material instance and texture.
Glyphs break two of those:

1. **A glyph's letter is in its mesh.** `text_system.rs` makes each glyph a
   `RenderableComponent::square()` with a `UVComponent` (its atlas rectangle);
   `RenderableSystem` bakes those UVs into a cloned mesh, cached per distinct
   UV set (`uv_mesh_cache`). Every distinct letter is a different mesh, so
   only repeats of one letter can share a draw.
2. **Each text block has its own SDF material instance.**
   `configure_sdf_material` adds a fresh `MaterialComponent` (font-sdf.frag,
   threshold, smooth_edges) under every text block, so glyphs of different
   blocks never share a material instance, even with equal values.

A third limit to check while fixing these: the opaque stream forms batches
from runs of matching instances in its order; glyphs interleaved with other
renderables in that order would still split runs.

## Plan

1. **Per-instance glyph rectangle.** All glyphs share the one unit-quad mesh;
   each instance carries its atlas rectangle (UV offset and scale) in the
   per-instance data, which the text material's vertex stage applies. The
   UV bake (`clone_mesh_with_uv_overrides`) stays for authored UV overrides,
   not glyphs. This touches the instance data layout and the vertex stage
   the SDF material uses; it must not add per-draw work for other materials
   (keep the field in the existing instance record if there's room, else a
   text-only instance stream).
2. **One shared SDF material instance** per distinct (threshold,
   smooth_edges, atlas) instead of one per text block: the text system keeps
   a small cache of material sources and points blocks at them.
3. **Check the batch order** so a text block's glyphs (and equal blocks)
   form runs: sort keys in the opaque/cutout stream, clip regions excepted.
4. **Then measure** with the census and a recording: expected text draws
   from ~600 to a handful (one per atlas, material and phase, plus clip
   regions), and CPU draw recording down accordingly.

Combining text into meshes (per line, so editable text or partial updates
rebuild one line) is the fallback if instancing can't get there; instancing
keeps glyphs individually updatable at no mesh-rebuild cost, so it comes
first.

## Also from the census

- Idle effects drawn at zero scale: laser beams (96 to 152 draws), muzzle
  flash cones and halos, the machine pistol's heat halo. Now hidden with
  `set_rendered(false)` between uses instead. Remaining zero-scale effects
  (glow_burst rays, plasma muzzle flash, overheat puffs, rocket and plasma
  explosions) are glow splats, which batch cheaply; move them to the same
  pattern when touched.
- The census credits engine-made nodes ("__text_block") past to their real
  owner, so the next census shows which texts (fps panel, gun ammo counters,
  monitors, map labels) are the most.

# Glow stacks: a quality knob, and what culling splats would buy

Date: 2026-12-12

Status: slice 1 built 2026-12-12, unbuilt and unrun here. Desktop and Android
(MMS and graphics settings only; neither renderer changed).

## Why

Fragment density maps raise the puppy room's frame rate on the Focus 3. That
points at fill: the window god rays are 60 large additive halos that overlap
the view when you stand near a window. The maintainer's notes (2026-12-12):

- splats should draw after opaque so depth hides them;
- culling the splat draws themselves on the CPU, e.g. the bedroom glow when
  you aren't placed or facing to see it;
- MMS primitives for stacks of splats like the window's, whose layer count
  the graphics settings can turn up or down without changing the colour
  balance: more layers, each fainter.

## Where things stand

- **Order: already opaque first, in both renderers.** Splats
  (`MaterialBase.splat()`) go to the unsorted single-layer transparent stream,
  drawn after the opaque stream with depth test on and depth write off
  (desktop: `AdditiveSplat` in the draw cache; Android:
  `VertexStage::Splat` in `renderer/pipeline.rs`, transparent batches after
  opaque in `renderer/mod.rs`). Opaque walls and furniture in front of a glow
  already reject its fragments at the depth test. No bucketing beyond
  "opaque, then splats" is needed for that.
- **There's no per-instance frustum culling** in either renderer. What isn't
  drawn is what scripts hide: room graphs (`room_graph.mms`) and
  `set_rendered`.

## What culling would and wouldn't save

- **Off-screen halos are already nearly free.** The GPU clips them before
  rasterising: a halo is one octagon, 8 vertices. CPU frustum culling them
  would save vertex work measured in hundreds of vertices, and each
  `set_rendered` toggle rebuilds the draw cache. Not worth it for splats on
  its own.
- **Halos in other rooms**: the room graph already stops drawing them.
- **On-screen halos are the cost**: every covered pixel runs the Gaussian
  fragment and a blend, per layer. That is what FDM reduces, and what the
  layer count reduces directly. So the first lever is fewer layers, then
  smaller quads.
- **Halos behind opaque geometry on screen** fail the depth test, but how
  early depends on the GPU. Both splat fragments `discard` outside the radius;
  with depth write off that shouldn't stop per-pixel early depth tests, but
  Adreno's low-resolution Z can be turned off for draws that discard or blend.
  Measure first (below) before changing shaders.

## Slice 1 (built 2026-12-12)

- `GraphicsSettings.glow.layer_scale()` / `set_layer_scale(x)`, clamped to
  0.2–2, default 1, in `GraphicsSettingsSystem` (resets on scene load like
  the others).
- `glow_stack(layers)` in `assets/components/materials/glow_stack.mms`. You
  author the full-quality layers ({ position, size, color with alpha }). It
  draws `round(n × scale)` of them, at least 1. Each drawn layer:
  - covers an equal slice of the authored run;
  - takes the alpha the authored layers have in that slice, so the total stays
    the same;
  - sits at the slice's alpha-weighted middle, with position, size and colour
    interpolated.

  At x1 the authored layers draw exactly. All stacks share one listener; a
  change rebuilds only stacks whose count changed. The material comes from
  an ancestor, so stacks stay one instanced draw.
- The puppy room's god rays (`rooms/puppy_room/windows.mms`) are glow stacks.
  At x0.2 each pane draws one layer of alpha 1.36 near the window, 12 halos
  instead of 60.
- Panel: **Glow layers** slider (x0.2, x0.4, x0.6, x1, x1.5, x2) in the full
  and mobile graphics panels. The player dock now forwards `mobile`, and
  puppy-droid's dock uses the mobile panel (refresh, foveation, skinning,
  glow) instead of foveation only.
- Spec: `docs/spec/graphics-settings.md#glow-layers`. Test:
  `glow_stacks_follow_the_layer_scale_and_keep_their_total_alpha`.

## Measure

On the Focus 3 in puppy-droid, standing about 1 m from the middle window and
facing it, with Android GPU timing on (`renderer/gpu_timing.rs`), record the
eye pass time at:

- glow layers x0.2, x0.6 and x1;
- FDM off and on, for each.

Do the same on the GTX 1080 in XR at x0.2 and x1. If x0.2 recovers most of what
FDM did, fill from the stacks was the cost.

## Later slices (each needs approval)

1. **More users.** Move other layered glows onto `glow_stack`: the wall
   patches as single-layer stacks; the Radio Tower exit glow; lamp halos where
   they're layered.
2. **Tighter quads.** The on-screen radius clamp and culling bounds expanded
   by the radius, from [glow splats](glow-splat-material-base.md#first-slice-2026-12-01).
   Less fill per halo at the same look.
3. **Facing cull for one-sided stacks.** `glow_stack(layers, { facing })`:
   hide a stack while the viewer is behind its plane (a window's glow seen
   from outside). A slow tick (about 4 Hz) moves it through
   `set_rendered` only when the side changes, so the draw cache rebuilds only
   then. Useful only where room graphs don't already cover it.
4. **Early fragment tests on splat fragments.** If the measurement shows
   occluded halos still cost, try `layout(early_fragment_tests) in;` in the
   splat fragments (safe: they never write depth). Compare with and without
   on the Focus 3.
5. **Softer merged layers.** When one layer stands for several, widen its
   radius by the spread of the slice, so x0.2 reads as a blur rather than a
   brighter card. Judge it by eye at x0.2 first.

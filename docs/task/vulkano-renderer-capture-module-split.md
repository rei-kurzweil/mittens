# Vulkano renderer: capture module split (proposal)

`src/engine/graphics/vulkano_renderer.rs` is about 4500 lines. The
[multiview slices](material-pipeline-multiview-slices.md#desktop-rasterization-pipeline-split)
already propose moving pipeline creation out. This ticket proposes the other
cohesive group still in the root file: offscreen captures. Not scheduled;
implement only when approved.

## Proposed module

`vulkano_captures.rs` (included into `vulkano_backend` like the other
`vulkano_*.rs` helpers), holding:

- `MirrorOffscreenTargets` and `ensure_mirror_offscreen_targets`;
- `render_mirror_captures` and `render_camera_captures` (CubeCamera faces
  ride on the latter);
- `ensure_runtime_texture_target` (`apply_pending_runtime_texture_updates`
  and `retire_runtime_resources` already sit in `vulkano_material_bindings.rs`
  and could follow);
- the CubeCamera targets, which already live in
  [vulkano_cube_captures.rs](../../src/engine/graphics/vulkano_cube_captures.rs)
  and would join it.

The root keeps `VulkanoState`'s fields, construction, and the window and
XR frame entry points that call these.

## Constraints

- `impl VulkanoState` blocks only: no new traits, dynamic dispatch or extra
  indirection; capture targets stay allocated once and reused.
- Keep the submission chain order (captures before the views that sample
  them) and the mirror pause gate.

## Validation

- Mirror orientation and custom material tests (`vulkano_mirror_orientation_tests`,
  `vulkano_custom_material_tests`) pass unchanged.
- A camera capture, a mirror and a CubeCamera bake in one scene: same
  `views`, `record_ms` and queue submissions before and after.

## Also: the built-in shader modules (2026-12-22)

The 21 `vulkano_shaders::shader!` modules (the `*_vs` / `*_fs` mods near
the top of `vulkano_backend`) are another cohesive group: compile-time
shader declarations, no state. They could move to `vulkano_shader_modules.rs`
unchanged (the same `mod` names, so the pipeline code that uses them
doesn't change). The light-reading ones now also list
`include: ["assets/shaders/include"]` for the shared light include
(`docs/task/tube-lights.md`); keeping every macro in one file makes that
easy to apply consistently. It's a move with no runtime effect: the same
SPIR-V and the same pipelines.

# Partial instance-buffer uploads

Status: open, 2026-12-23. Found mapping transform changes
([transform fan-out map](transform-fan-out-map.md), hotspot 2;
`examples/transform-fan-out.mms`, "Partial instance uploads").

## Problem

`VisualWorld::update_model` (`graphics/visual_world/instance_updates.rs`)
stores a moved renderable's model and sets one `dirty_instance_data` flag.
Render prep then rebuilds the instance buffers whole
(`graphics/vulkano_frame_commands.rs`): opaque, outline, background, cutout
and overlay. One moving renderable (a train car, an avatar's mesh piece)
re-uploads every instance in the scene that frame, so the cost of anything
moving is proportional to the scene, not to what moved.

## Options

1. Dirty ranges: track which instance rows changed and upload only those
   (`copy_buffer` regions or a mapped ring with per-row writes). Instance
   order must stay stable between rebuilds; a topology change still rebuilds.
2. A dynamic band: renderables that moved recently live in their own small
   instance buffer per pipeline, rebuilt every frame; static ones stay in a
   buffer rebuilt only on topology change. Simpler bookkeeping, one extra
   draw range per batch.
3. Per-batch dirty flags: rebuild only the batches (material and mesh
   groups) holding a moved instance.

Option 3 is the smallest first step; 2 fits trains and avatars best.

## Constraints

- AGENTS.md: keep batched draws and avoid per-draw allocations; the XR2
  tiling notes apply to any new intermediate buffers.
- Draw census (`Performance.request_draw_census`) to confirm batch counts
  don't grow.

## Validation

- Line 1 with the train moving: upload bytes per frame drop from the whole
  scene's instances to the train's.
- GPU and CPU frame time on the GTX 1080 and Focus 3, before and after.

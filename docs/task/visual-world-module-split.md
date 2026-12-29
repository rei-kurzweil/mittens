# VisualWorld module split (proposal)

`src/engine/graphics/visual_world.rs` is about 2850 lines. Some parts
already live under `visual_world/` (`instance_updates`, `draw_cache`,
`render_streams`, `cache_profile`, `diagnostic_hooks`). This ticket proposes
moving the remaining responsibility groups out of the root file. It is not
scheduled; implement it only when approved.

## Proposed modules

- `visual_world/skinning.rs`: bones palette, free ranges, dirty bone
  ranges, deformation range allocation, `set_skin_matrices`,
  `update_skin_range` and `sync_deformation_ranges` (about lines
  650–1950 today, the biggest block). The module exists already, holding
  the shared palettes (`set_shared_skin_matrices`, `bones_release`
  and the `bones_shared_refs` counts) and the skinning influence setting. The
  rest moves in beside them. Preserve cache invalidation on an influence-mode
  change and the constant-time check on subsequent frames.
- `visual_world/cameras.rs`: `CameraData`, `VisualCamera`, the camera
  setters and getters, the viewport and the 2D camera.
- `visual_world/lights.rs`: `VisualLight`, upsert, unregistration and dirty
  tracking. Preserve light order and keep removals out of frame updates.
- `visual_world/mirrors.rs`: mirror registration, capture flags,
  quality override, texture keys and the planar-candidate query used by
  `MirrorSystem`.
- `visual_world/anime_shading.rs`: `AnimeShadingParams`,
  `ToonOutlineParams`.
  Keep parameter packing and cache keys identical and validate that unbound
  imports and explicit built-in Anime materials get the same defaults.
- The root keeps the `VisualWorld` and `VisualInstance` structs, `new`,
  `clear` and the plain config accessors.

## Constraints

- These are `impl VisualWorld` blocks in child modules; no new traits,
  dynamic dispatch or extra indirection.
- The stream and order accessors stay as borrowed slices; no per-frame
  allocations.
- Field visibility widens only to `pub(super)` where a child module
  needs it.

## Validation

- `cargo build --release` and `cargo test --release --lib`, with the same
  failure set as before the split.
- The interceptor CPU matrix (`tests/profile-interceptor-cpu.sh`) shows
  no change in prepare and record times.

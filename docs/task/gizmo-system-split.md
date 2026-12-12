# Split gizmo_system.rs by responsibility

Status: proposal, 2026-12-12. Not started. Do it only when requested or approved
(AGENTS.md).

`src/engine/ecs/system/gizmo_system.rs` is 2,665 lines. The editor scene patch
(`editor-scene-overrides-save.md`) added a call in `on_drag_end` that records the
finished move. The file holds five separate jobs.

## Proposed modules (under `src/engine/ecs/system/gizmo/`)
- `mod.rs`: `TransformGizmoSystem`, `new`, `set_editor_context_state`,
  handler installation (`install_scoped_handlers_for_gizmo`), and
  `tick_with_queue` (XR controller rotation polling, camera scales).
- `drag.rs`: the drag handlers (`on_parent_changed`, `on_drag_start`,
  `on_drag_move`, `on_drag_end`, `gizmo_input_suppressed`), and the
  per-drag state reset. This is the main per-frame path during a drag.
- `space.rs`: the pure math. That's the matrix helpers, the
  world/local/parent conversions, translation axes and planes,
  `translation_drag_next_local`, planar drag and snapping,
  `resolve_translation_space` / `resolve_rotation_space`, twist angles and
  `apply_rotation_from_start`. Most of the existing tests move here.
- `visual.rs`: `register_transform_gizmo` (the 9-part visual subtree, about
  630 lines) and `update_camera_scales`.
- `pick.rs`: `resolve_gizmo_op_for_renderable`,
  `resolve_gesture_coord_type_for_renderable` and `gizmos_for_hit_renderable`.
- The debug flag helpers and `log_apply` / `sanity_check_transform_values`
  go with `drag.rs`.

## Performance constraints
- Keep the drag path direct. The handlers call the math as plain functions
  (no trait objects or dispatch tables), and moving code between files
  changes nothing at runtime.
- No new per-move allocations. `on_drag_move` keeps writing the target
  through `TransformComponent::set_position` / `set_rotation_quat` as today.
- The scene patch hook stays on drag end only, never on drag move.

## Validation
- `cargo test --lib gizmo` before and after, with the same test names
  passing (the tests move with the math into `space.rs`).
- Drag translate, plane-translate and rotate by hand on desktop and in XR
  in a scene with an `ED` root (`examples/mitten.mms`).

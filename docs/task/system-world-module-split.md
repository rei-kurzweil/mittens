# SystemWorld module split (proposal)

`src/engine/ecs/system/system_world.rs` is about 3050 lines. The update
already lives in `system_world_update.rs`, and the state in
`system_world_state.rs`. This ticket proposes moving the remaining
responsibility groups out of the root file. It is not scheduled; implement
it only when approved.

## Proposed modules

- `system_world_tests.rs`: the `#[cfg(test)] mod tests` block (lines
  81–1310 today, about 1230 lines: the avatar stage, secondary motion,
  stencil and mirror tests).
- `system_world_signals.rs`: `process_signals` (dispatch, intent execution
  and the frame timings' signal tally).
- `system_world_registration.rs`: the `register_*` / `remove_*` family
  (lines 1530–2740 today: editor, input, XR, lights, raycast, animation,
  audio and clock registration).
- `system_world_transforms.rs`: `apply_transform_immediate`,
  `apply_emissive_immediate`, `tick_transition_runtime`, `update_transform`,
  `update_emissive_intensity` and `remove_transform`.
- Delete `execute_intent_signal`, which is `#[cfg(any())]` (never
  compiled) and about 320 lines, rather than moving it.
- The root keeps `SystemWorld::new`, the profiling toggles, cameras and
  `process_commands`.
- In `system_world_update.rs`, group network receive, motion probes and
  blends, and their command flushes in a network update phase. Preserve
  the order relative to physics, cameras, and avatar IK. Compare per-phase
  timing and run motion blending and peer avatar replay tests.
- Keep [voice lifecycle hooks](voice-chat-system.md) at session and source
  registration and teardown boundaries. Codec, packet, and PCM processing
  runs on the workers and audio callbacks. Measure frame update time with
  several active voice streams alongside the existing telemetry.
- Keep XR graphics feedback with the camera and XR phase. Publish the cached
  resolution only on change and verify the phase introduces no runtime queries.

- Subtree removal (`remove_subtree_immediate`): the per-node fan-out to
  each system's removal hook (transform operators, animation runtimes,
  multiplayer, HTTP, transitions) is its own concern and grows with every
  system that keeps per-component state; it belongs in a removal module with
  one documented list of hooks, so a system can't be forgotten (animation
  runtimes leaked until 2026-12-16 for that reason).

## Constraints

- These are `impl SystemWorld` blocks in child modules; no new traits,
  dynamic dispatch or extra indirection.
- `process_signals` keeps its single loop and its borrow pattern, so the hot
  path doesn't change.

## Validation

- `cargo build --release` and `cargo test --release --lib`, with the same
  failure set as before the split.
- `profile_minimal_town_plasma`, with `update_ms` and the per-phase means
  unchanged within noise.

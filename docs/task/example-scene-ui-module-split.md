# Group scene setup in the larger authored examples

When a split is approved, group the stage and calibration UI in
`mittens-corp-agc.mms` and its desktop counterpart, and keep the avatar,
motion and AGC wiring cohesive. Keep the scene controls and player setup
separate from the environment and props in `paper-craft.mms` and
`sweeping-zone-query-events.mms`. Extend the existing Sakura scene split
proposal to cover the drone-conversion examples' player and workbench setup.

Keep existing scene transforms and component names used by other modules.
Preserve mesh batching and event-driven panel creation so no work moves into
a frame callback. Compare scene load time and verify desktop and XR input,
the dock's panel lifecycle, calibration restore, and each demo's controls.

Group the Universe panel fixtures by dock and panel lifecycle when splitting
`src/engine/universe_tests.rs`. Keep the shared event pump and preserve the
tests' real click dispatch and frame ordering.

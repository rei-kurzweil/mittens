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

Group avatar roster and picker setup separately from scene assembly in the
larger examples that build their own panels, including the Interceptor scenes,
Path Finding Benchmark, Subway Station, and Radio Tower. Keep scene-specific
actor selection and reset behavior at the call sites. Preserve lazy panel
construction and existing render batches, then check panel selection, avatar
swaps on both peers, startup time, and steady-state frame timing.

Keep the peer avatar's model and face bindings together in
`assets/components/network/peer_players.mms`, separate from session lifecycle
and outgoing sampling. Preserve change-driven subscriptions and the existing
per-peer update rates. Validate rejoining, swapping while connected, and
resolving blink, mouth, and emote updates on the current model.

Group the multiplayer tests by transport, shared props, and avatar
replication when splitting `src/scripting/multiplayer_tests.rs`. Keep the
loopback fixtures and shared render pump so the avatar tests still exercise
real packet delivery and model initialization. Check port isolation and
preserve the existing frame and timeout budgets.

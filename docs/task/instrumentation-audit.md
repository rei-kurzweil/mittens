# Instrumentation audit (proposal)

Profiling hooks have accumulated across several investigations. Some are
always on in release builds; others hide behind environment variables. This
ticket lists them so that a later pass can decide which ones to keep, which
to compile out, and which to delete. Compiling them out is the scope of
[opt-in-system-mms-vulkano-xr-profiling.md](opt-in-system-mms-vulkano-xr-profiling.md).
It is not scheduled; implement it only when approved.

## Always on (release builds)

These feed `Performance.get_timings_per_frame()`, the HUD's performance
readout and its recordings (`benchmarks/perf-*.mms`).

- `frame_timings` parts: update, scripts, prep, record and wait take a few
  clock reads per frame, and GPU timestamps run only while the readout asks.
- Update phases (`update_phases::NAMES`, `update_cpu_profile_off::Timer`):
  one clock read per phase mark. `animation_signals`,
  `animation_command_flush` and `transitions` were split out of
  `animation_signals_transitions` on 2026-12-06.
- Skinning counts (`SkinnedMeshSystem` → `add_skinning`): two integers per
  tick.
- Signal census (`SignalTally` in `process_signals`, added 2026-12-06): two
  clock reads and a short linear search per dispatched signal, then one lock
  per `process_signals` call. This is the costliest hook here. Measure it in
  a scene with many signals before keeping it always on.
- Zone observation counts (`add_zone_observation`, added 2026-12-06): one
  lock per tick.

## Environment-gated

- `MITTENS_PROFILE=1`: prints `[Frame]` lines once a second.
- `CAT_PROFILE_SYSTEMS`, `CAT_PROFILE_IMPORTED_BINDINGS` and the `vr_perf`
  stages.
- About 30 `CAT_DEBUG_*` print switches, which come in families: skin
  (`SKIN_APPLY`, `SKIN_SET`, `SKIN_UPLOAD`, `SKIN_HIST`, …), gizmo, XR hand,
  material cache and renderable mesh stats. Each one costs a `OnceLock` read
  on its hot path, and many of them are leftovers from bugs that have since
  been fixed.

## Test-only

- `update_cpu_profile`: callback, host, world-query and transform-site
  profiling, used by the headless benches (`mms_scene_bench` and the
  town/sakura/ship profiles).

## Questions for the audit

- Which `CAT_DEBUG_*` switches still answer a question anyone asks? Delete
  the rest.
- Should the signal census become opt-in (enabled while the readout is
  recording)? Decide after measuring its cost.
- Should the phase list shrink once the Subway Station investigation ends?

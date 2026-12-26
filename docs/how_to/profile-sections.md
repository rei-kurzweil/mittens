# Timing script sections (`Profile`)

AI, multiplayer sync and other per-frame script work is written with timing
marks from the start, so a live session (headset included) can show where
script time goes. The marks are cheap to leave in and easy to remove later.

```mms
Profile.begin("raiders.retarget")
retarget()
Profile.end("raiders.retarget")
```

Run with `MITTENS_PROFILE=1`: once a second each label prints as

```
[Profile] raiders.retarget: 0.412 ms/s over 4 calls (worst 0.130 ms)
```

largest total first (milliseconds per second of wall time, so 11 ms/s at
90 Hz is a whole frame's budget every second). Without the variable each
mark is one host call that checks a flag and returns. `Profile.enabled()`
says whether it's on, for code that would build something only to time it.

Conventions:

- Label by system and step: `npc.tick`, `turret.find_target`,
  `raiders.retarget`, `map.presence`, `monitor_lights`.
- Wrap a handler's body in a function and time the call, so early returns
  can't skip the `end` (see `npc_tick` in `target_practice.mms`).
- Every instance shares its label (all turrets add to `turret.tick`); the
  call count shows how many ran.
- Nested sections are timed separately; an outer one includes its inner
  ones.
- Marks are for steady per-frame or periodic work; one-off loading is the
  scene bench's job (`mms_scene_bench`), whole-frame comparisons
  `Benchmark.start`/`stop`'s.

Marked so far: `npc.tick` (every target_practice NPC, raiders included),
`raiders.retarget`, `raiders.visibility` (which raiders are drawn), `turret.tick` (all turrets, one shared callback),
`turret.find_target`, `security.watch` (the Subway Station's targets and
their rooms, once for every turret), `monitor_lights`, `map.presence`.

First headset numbers (2026-12-03, before the fixes below): turrets 21.5 to
23.3 ms/s, of it target search 9.3 to 12.4 (about 0.4 ms a search, each
turret locating every target in the room graph itself); NPC ticks 4.8 to
9.2; monitor lights 2.4 to 3.0; raider retargeting 0.3 to 0.5. Fixed by
looking up targets' rooms once for all turrets (`security.watch`, 5 Hz),
one shared turret callback, and status lights stepped at 20 Hz instead of
every frame.

Implementation: `src/scripting/profile_api.rs`.

## Whole-frame timings (`Performance.get_timings_per_frame()`)

Where each frame's time goes, averaged over the last whole second, in
milliseconds per frame:

```mms
let t = Performance.get_timings_per_frame()
// { fps, frame_ms, update_ms, script_ms, systems_ms, prep_ms, record_ms,
//   gpu_ms (null until measured), views, components, renderables, drawn }
```

- `update_ms`: the whole update; `script_ms` is its MMS part (callbacks and
  keyframe callbacks), `systems_ms` the rest (transforms, animation,
  physics, IK, networking, command processing).
- `prep_ms`: render prep before recording (uploads, visual sync).
- `record_ms`: building every view's command buffers.
- `gpu_ms`: GPU time over every view (`views` a frame: both eyes, security
  camera captures, the window), from timestamps around each view's
  commands. Calling turns this on until 2.5 s after the last call; it costs
  two tiny command buffers per view.

- `components`, `renderables`, `drawn`: components in the world, the
  renderer's instances, and those in a draw stream (not hidden by rooms,
  LOD or `set_rendered`, not invisible proxies). All stored counts: the
  map's and list's lengths, and `drawn` tallied while the draw cache
  rebuilds (only when something changed), so reading them walks nothing.

- `lights`, `drawn_lights`: point/spot lights registered, and those in the
  light buffer (not under a hidden subtree; the shader takes the first 64
  and every lit pixel loops over them).

- `systems` ([{ name, ms }]) and `systems_top` (the same as a string):
  the frame's six most expensive phases in ms per frame (the phases of
  `src/engine/update_phases.rs`: velocity contacts, transforms, skinning,
  avatar IK, ...), timed live by the system update's phase marks. The
  `prep_*` and `record_*` phases split up `prep_ms` and `record_ms`. With
  `MITTENS_PROFILE=1` a `[Frame] systems:` line prints them each second.

- `skinned`, `drawn_skinned`: skinned renderables, all and drawn (tallied
  with `drawn`). `skins_updated`, `joints_updated`: rigs posed and joint
  matrices computed per frame, hidden rigs included (posing doesn't look
  at drawing).

`xr_fps_readout` (the fps beside the health bar) shows GPU, scripts and
render (prep plus recording) above the fps. Below it, clicked with a
pointer: `1 s` / `1 min` radio options (the last second, refreshed every
second, or the last minute's average, refreshed every minute) and `hide 1
min`. A looping one-second clip drives it, so no script runs between
ticks; GPU timing lapses 2.5 s after the last call, so a hidden readout
measures nothing. With
`MITTENS_PROFILE=1` a `[Frame]` line prints once a second with all of it,
next to the `[Profile]` sections that break the script time down.

`worst_frame_ms` is the longest frame of the second: hitches show there,
not in the mean.

Recording: the red square left of the fps number starts recording (it
glows) and stops on a second click. Each second's figures are kept and
`Performance.save_benchmark(snapshots)` writes them to
`benchmarks/perf-<UTC time>.mms` (ignored by git) as
`export let snapshots = [{ second fps frame_ms worst_frame_ms gpu_ms
script_ms systems_ms prep_ms record_ms components drawn renderables }, ...]`;
the path prints and shows in the title. The host picks the file name;
scripts only pass the data.

Marks: `Performance.mark(text)` notes a moment, and the recorder puts it in
that second's `marks` field (`Performance.take_marks()` hands them over
once). The log marker pad's four buttons mark theirs as "red circle #1" and
so on; `grep -n 'marks = "[^"]' benchmarks/perf-*.mms` finds them.

`Performance.now_seconds()` is the scene clock at the start of the frame:
subtract two readings to see how long ago something was.

Implementation: `src/engine/frame_timings.rs`,
`src/engine/graphics/vulkano_gpu_timer.rs`, `src/scripting/performance_api.rs`.

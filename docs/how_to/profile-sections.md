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

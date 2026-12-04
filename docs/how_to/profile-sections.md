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
`raiders.retarget`, `turret.tick`, `turret.find_target`, `monitor_lights`,
`map.presence`.

Implementation: `src/scripting/profile_api.rs`.

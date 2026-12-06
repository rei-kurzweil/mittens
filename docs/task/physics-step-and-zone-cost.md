# Physics step, contact and zone observation cost

Date: 2026-12-06

Status: A and B1 done (unbuilt, 2026-12-06). B2 is diagnosed and
instrumented; the fix waits for the recording to confirm it. C–E planned.

## Problem

Subway Station runs at 9–17 FPS in the headset while Minimal Town's bench
runs at about 87 FPS. The HUD recording (2026-12-06, raiders fighting, player
in the stairwell) shows these costs per frame:

| Phase | ms | Runs |
|---|---|---|
| `velocity_contacts` | 7–12 | per physics step |
| `contact_before_velocity` | 5–10 | once per frame |
| `animation_signals` | 6–9 | once per frame |
| `zone_observation` | ~6 | once per frame |
| `velocity_integrate` | 5–6.5 | per physics step |
| `velocity_command_flush` | 3–8 | per physics step |

Physics runs in fixed 1/120 s steps, up to `MAX_STEPS` (8) per frame. At
10 FPS every frame runs about 8 steps, so the per-step phases (about
2–2.5 ms a step) feed back into the frame time that sets the step count.

`CAT_PROFILE_SPATIAL=1` (same scene): an average contact pass takes
0.90 ms, of which 0.68 ms is broad-phase maintenance. Query and exact tests
together are 0.13 ms, with about 200 candidate pairs per pass. The broad
phase rebuilds on roughly every pass (`rebuilds` climbs with `passes`). The
line averages the pre-step pass with the in-step passes, so it doesn't
explain `contact_before_velocity` on its own.

## Where the work comes from (code reading)

- **Velocity step** (`VelocitySystem::step`): every enabled body, every
  step. Each step looks up the driven transform, parent rotation and gravity
  provider by walking ancestors. Gravity applies to grounded bodies too, so a
  resting body moves down slightly each step. The move goes out as an
  `UpdateTransform` intent, the flush propagates the body's whole subtree,
  contact pushes it back up, and that correction propagates again. Nothing
  sleeps.
- **Pre-step contact phase**: avatar capsule re-evaluation, one full contact
  pass (with broad-phase sync), `transform_changed_batch` on the corrections,
  and climbing preparation. The in-step contact pass is about 1.1 ms, so most
  of the 8 ms is likely outside the contact pass itself. This needs markers.
- **Zone observation** (`ZoneObservationSystem::tick`): every frame it walks
  every `CollidableComponent` (static ones included) to find movers, resolves
  each mover's target (possibly a component-reference lookup), computes world
  bounds, and tests every event-enabled sensor against every mover. There is
  no spatial index and no state kept between frames.

## Slices

Each chunk is sized to implement, then test in one headset recording with
the same scene state as the baseline (raiders fighting, the stairwell).

### A. Measure (small)

- Velocity counters in `frame_timings`, per frame: enabled bodies, bodies
  moved, bodies grounded and still (could sleep), intents pushed.
- Markers inside `contact_before_velocity`: `capsule_prepare`,
  `static_contact`, `contact_propagation`, `climbing`.
- Record. This shows which of B–D pays the most, and what the zone counts are
  (`zone_sensors`, `zone_movers`, `zone_pairs`).

Done: `physics_steps`, `step_bodies`, `step_resting` and `step_moved` in
the timings and recordings, and `contact_before_velocity` split into
`capsule_prepare`, `static_contact`, `contact_propagation` and
`climbing_prepare` (the remainder).

### B. Cheap wins (small, independent)

B1 done: `MAX_STEPS` is 4 (it was 8); `MITTENS_PHYSICS_MAX_STEPS=n`
overrides it, for comparing without a rebuild.

B2 diagnosis: `CollidableBvh::sync` re-resolves every collidable whenever
`world.query_revision()` changed since its last sync. Every component
removal and every raw record write bumps the revision: names at creation,
`add_child` and the detach family, the UDP channel API. In a live scene that
happens every frame, so the frame's first contact pass (the pre-step one)
likely pays a full refresh of about 2900 collidables. Proving it: the
`[spatial-profile][contact]` line now prints `full_refreshes` (cumulative,
like `rebuilds`) and `worst_maintenance_ms`. If `full_refreshes` climbs about
once per frame and `worst_maintenance_ms` is several ms while the average is
low, that's it. The fix is to drop the revision-wide refresh and track
reparented subtrees. `add_child` and the detach family record the child; sync
then refreshes the collidables under recorded children, plus the dirty set as
now. Removals and typed writes are already in `contact_changes`. This needs
tests for: a subtree with collidables attached under a CollisionContext,
moved out of one, and attached after its collidables registered.

- **Step budget**: lower `MAX_STEPS` to 3–4, or make it adaptive (fewer steps
  while frames are slow, the rest dropped as now). Physics runs slower than
  real time below about 30–40 FPS instead of spiralling.
- **Broad-phase rebuilds**: find what forces a rebuild on every pass (a
  mover-set change, a context prepared each pass, or a moving static) and
  turn it into refits.
- Validate: `velocity_*` totals drop at low FPS; the
  `[spatial-profile][contact]` line shows `rebuilds` no longer tracking
  `passes`; vehicle and NPC motion looks the same at 60+ FPS.

### C. Sleeping bodies (medium; probably the biggest win)

- A body that's grounded with linear and angular speed under a small
  threshold for about 0.5 s sleeps: no integration, no gravity, no contact
  pass, no intents.
- It wakes on any of: a velocity set or added by script, `Acceleration.drive`
  or driver input, a grab or mount, a blast or impulse, a contact from a
  moving body, its support moving or disappearing, reparenting, or a
  teleport.
- Counters: sleeping bodies per frame.
- Tests: rest leads to sleep; each wake cause wakes it; a sleeping truck
  drives off when a driver throttles; an item on a moving train car doesn't
  sleep (its support moves); a sleeping body hit by a rocket blast flies.
- Validate: `velocity_integrate`, `velocity_command_flush` and
  `velocity_contacts` scale with moving bodies, not all bodies.

### D. Zone observation (medium)

- Keep the mover set between frames. Update it when collidables are added,
  removed, enabled or disabled, or change mode, instead of scanning all of
  them each tick.
- Re-test only pairs where the sensor or the mover moved since the last
  tick. Overlap state otherwise can't change; exits for removed participants
  keep their current rules.
- Index sensors spatially (reuse the static-contact broad phase, or a grid),
  so a mover tests only nearby sensors.
- Tests: the existing enter/exit tests, plus a mover that stops inside a
  sensor (no repeated enter), a sensor that moves onto a still mover (enter),
  and a mover disabled while inside (exit rules unchanged).
- Validate: `zone_observation` tracks movers × nearby sensors, and the
  `zone_*` counts show the drop.

### E. Per-step transforms without the intent round trip (larger; after C)

- Inside the steps, write the body's own world matrix directly. Propagate
  subtrees once after the last step, as `transform_deferral` already does for
  visuals.
- Only if B–D leave `velocity_command_flush` significant.

## Validation baseline

`benchmarks/perf-2026-12-06_01-57-48.mms` (73 s, before any of this). Each
chunk's recording should be compared against it.

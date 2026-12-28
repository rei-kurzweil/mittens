# Paths and PathConstraint

Status: slice 1 implemented 2026-12-23, unbuilt (no toolchain where it was
written): `PathComponent` (`component/path.rs`, points or straight and arc
segments), `PathSamples` (`system/path_samples.rs`: arc-length resampling,
frames, `closest`, tests), the script methods (`scripting/path_methods.rs`,
bindings in `registries/path_registry.rs`), "show paths" in the editor
settings panel (`system/path_visualization_system.rs`, drawn while an editor
is open and the row is on), and Line 1's path (`ttc_line_1_route.mms`: the
train's `line_point` every metre, returned as `path`). Checked in the headset 2026-12-23: the tube follows the train's track
from Union through the U bend, the flares, Davisville's three-track section
and Eglinton up to Finch. The path is good to build from.
Slice 2 at today's length implemented 2026-12-23, unbuilt: the line is
data in `ttc_line_1_route.mms` (`west` and `north`: each piece's kind, id
and length out from Union), giving the corridor's centreline as a Path
(segments: the west run heading -X, the west bend, Union, the east bend,
the north run); every station, flare, bore, trench, tunnel piece and room is
placed at a frame sampled from it (`at_line`). The train's track is a second
Path, the centreline moved sideways by the track's offset (`track_offset`:
Union's and each flared station's track and S curves, the twin bores' S),
and the train is placed along it (`place()` reads `track.frame(d)`), so
`line_point` is gone. The scene should look as before.

Slice 3 implemented 2026-12-23, unbuilt: `PathConstraintComponent`
(`component/path_constraint.rs`: `s` as f64, speed and direction, commands
Hold / GoTo(s) / Run(speed), `max_speed`, `accel`, `brake`, `contacts`,
`follow(lead, offset)`; the motion and braking curve in `advance`, tested),
stepped by `path_constraint_system.rs` in each physics step after velocity
integration and before the carry (leads, then followers), posing its nearest
transform so its contacts (offsets along its +Z, which the body declares:
a car's bogie centres from `subway_car`) lie on the path (two: a chord),
in the transform's parent frame. The path system knows nothing of bogies.
MMS: `PathConstraint.path(p).at(s).max_speed(..).accel(..).brake(..)
.contacts([z, ..])`, `.follow(lead, offset)`; methods `s`, `speed`, `arrived`,
`go_to`, `run`, `hold`, `set_s`, `set_speed`, `set_max_speed`. The
`velocity()` and `set_velocity(mps)` methods read and correct signed speed
in the path's direction. Line 1's cars
each carry one (the middle car leads); the frame handler only decides
(go_to the next stop, hold while dwelling or paused, run by the console's
throttle in override) and the peer runs the same commands, corrected when it
drifts more than 0.5 m from the host. Differences from the plan: speed lives
on the constraint, not on a Velocity raised by an Acceleration; no marks or
limits yet (the script still knows its stops); no arrival event (scripts
read `arrived()`).

Open on the path itself: only the Yonge side (Union to Finch) is built.
The University-Spadina side (Union to Vaughan Metropolitan Centre) isn't:
from Union it heads west and north in alternating stretches (University
Avenue, Spadina, Allen Road, through Downsview to York University and
Vaughan). The real Line 1 is one U through Union, so eventually one path
from Finch through Union to Vaughan; the scene's west side is a stub today
(`left_run`, LEFT_PIECES). Importing the centreline from OpenStreetMap,
scaled to the scene, is one way to author it.

Related: [TTC Line 1 Rocket cars](ttc-rocket-cars.md), item 10 (cars on a
track; this doc is its API and slices), item 2b (jitter);
[script writes reach physics a frame late](script-writes-frame-lag.md);
[mesh baking pipeline review](mesh-baking-pipeline-review.md);
[gravity and acceleration velocity drivers](gravity-and-acceleration-velocity-drivers.md).
Not to be confused with `PathGraph` (a waypoint graph for path finding).

## Outcome

A path is the source of truth for a line: authored once in MMS, sampled by
the engine, drawn in the editor to check it, used at load to build the
track and tunnel pieces along it, and used every physics step to keep cars
on it. Cars move by a forward speed on a `Velocity` (raised and lowered by
an `Acceleration`); a `PathConstraint` sets the rest of their pose inside
the physics step, so riders aboard are carried by exact motion: no frame
tick moving the train, no jitter, no frame of lag.

## What exists

- Item 10's plan: samples every 0.5 m of arc length (position and rotation;
  lerp and normalized lerp), a car posed from its two bogie points at
  `s +- spacing / 2` (a chord), coupled cars at fixed offsets of `s`, all in
  the physics step.
- `Velocity` integrates parent-local linear and angular velocity into its
  child transform each fixed step, with providers: `Gravity`,
  `Acceleration.local(vec3).max_speed(n)` (native m/s^2, capped along its
  direction), `Acceleration.drive()` (a chassis drive with throttle,
  steering, braking; `velocity_drive.rs`).
- The carry reads each deck's motion per fixed step (`attachment_carry.rs`).
- `line_point(d)` in `ttc_line_1_route.mms` computes the line from
  straights, flares, the bend and the bores; `d` is not exactly arc length
  (flares are parametrized along Z), so the path resamples by arc length.
- `T` takes a quaternion (`rotation_quat` / `quat`), so a sampled frame
  places a piece directly.
- The editor settings panel has visibility rows ("show zones": a row kind
  handled in `editor/settings_panel.rs`, drawn by
  `zone_visualization_system.rs`); "show paths" joins them.

## MMS API

```mms parse-only
// One centreline, resampled by arc length when built. Author it as
// segments or as points (tangents from the points; an optional fourth
// value is roll, for cant).
let line = Path.spacing(0.5) {
    name = "line_1"
    segments([
        { straight = 45.0 },
        { arc = 280.0 angle = -1.57 },
        { flare = 18.0 offset = 1.3 }
    ])
    up([0.0, 1.0, 0.0])
}

// Queries (host methods on the Path):
line.length()                 // metres
line.frame(s)                 // [position, quaternion] at distance s
line.frame_at_t(t)            // t in 0..1 of the length
line.sample(i)                // the i-th sample, [position, quaternion]
line.sample_count()
line.frames(from, to, every)  // a list of frames in one call (building)
line.closest(point)           // { s, position, distance } nearest a point

// A car: Velocity holds its forward speed (local -Z); the constraint sets
// its pose from its bogies on the path each physics step.
let lead = Velocity {
    Acceleration.local([0.0, 0.0, -1.0]).max_speed(20.0)
    PathConstraint.path(line).at(12.0).bogies(10.0)
    T { car.root }
}
// A following car: the lead's s plus an offset, so spacing can't drift.
Velocity {
    PathConstraint.path(line).follow(lead, -15.6).bogies(10.0)
    T { car2.root }
}

// Script side: decisions only.
constraint.s()
constraint.speed()
constraint.stop_at(840.0, 1.2)  // brake to stop at s; the curve runs engine-side
```

`closest(point)` serves anything that needs to know where it is along the
path: placing a station by where it already sits, snapping editor picks,
sampling near the viewer, a rider's distance along the line.

## Backend

Recommended: a small rail system stepped in the physics loop just before
velocity integration.

- Path data: samples evenly spaced by arc length (positions `f32`,
  rotations as quaternions), built at load from the authoring; frame lookup
  is `s / spacing` (no search), then lerp and normalized lerp. Chord error
  on a curve of radius R is `spacing^2 / (8 R)`: 0.3 mm at 0.5 m and 100 m.
  `closest` uses a coarse BVH or grid over sample segments, then projects
  onto the nearest segments.
- Constrained bodies: `s` as `f64` (exact spacing and coupling over 16 km of
  round trips); each step `s += speed * dt` from the Velocity's forward
  component (so `Acceleration` works unchanged), then the bogie pose written
  to the driven transform, before the carry. Followers read the lead's `s`.
- `stop_at` runs the braking curve (`sqrt(2 a remaining)`) engine-side.
- Multiplayer syncs `s` and speed.

Considered:
- Inside `VelocitySystem::step` as a special case: least wiring, but that
  system is already large, and rails will grow junctions and scheduling.
- Rails as constraints in the particle solver (XPBD, as ragdolls): wheels
  as particles on two rail paths, the body a rigid cluster, so a missing
  rail lets a car tip off. The derailment stage, later; the kinematic
  constraint hands off to it.

Later, two rails: `Path.offset(line, +-0.7475)` derives each rail from the
centreline (half the 1.495 m gauge), and
`PathConstraint.rails([left, right])` tests contact per rail. Authoring
stays one path.

## Building along the path

At load, MMS loops over `line.frames(...)` and places pieces with
`T.position(p).rotation_quat(q)` into a `CombineMesh`: fine for tens to
hundreds of pieces (lights every 8 m, alcoves, rings, signals). Thousands
(sleepers every 0.6 m over 16 km is about 26,000) are better built once and
repeated by the bake (an array-along-a-path operator on `CombineMesh`), so
the script doesn't run per copy; see the
[mesh baking pipeline review](mesh-baking-pipeline-review.md).

## Real speeds (Line 1, Toronto Rocket)

Gathered 2026-12-23 (sources below):

- Top speed: 88 km/h by design; 75 km/h (20.8 m/s) in service.
- Acceleration 0.90 m/s^2; braking 1.35 m/s^2 in service, 1.5 emergency
  (Wikipedia; no TTC document found).
- Finch to Union: about 29 minutes for about 16 km (a trip planner's
  figure; no official run time or per-station distances found). 17
  stations, 16 gaps, about 1 km each on average.

Check: reaching 20.8 m/s takes 23 s over 241 m and braking from it 15 s
over 161 m, so a gap shorter than about 400 m never cruises (some downtown
gaps barely do). A 1 km gap takes about 67 s; 16 gaps about 18 minutes of
running; with about 30 s dwell at 15 intermediate stations (7.5 min) and
slower stretches (curves, Rosedale, Hogg's Hollow) that's 26 to 29 minutes,
matching.

For the scene: today `TRAIN_SPEED` 14 (50 km/h), `TRAIN_ACCEL` 1.0,
`TRAIN_BRAKE` 1.2, `TRAIN_DWELL` 25; real values 20.8, 0.9, 1.35, about 30.
Today's gaps (`GAP_LENGTH` 60 m, bores 120 m) are too short to reach top
speed at all; the real profile shows only with life-scale gaps, which
need real per-gap distances (the TTC's GTFS feed, `stops.txt` and maybe
`shapes.txt`, would give exact station positions).

Sources: [Toronto Rocket (Wikipedia)](https://en.wikipedia.org/wiki/Toronto_Rocket),
[TTC operating statistics 2016, Toronto Rocket](https://www.ttc.ca/transparency-and-accountability/Operating-Statistics/operating-statistics-2016/toronto-rocket-subway-trains),
[Finch to Union (Rome2Rio)](https://www.rome2rio.com/s/Finch-Station/Union-Station-Bus-Terminal).

## Full length (baseline)

2026-12-24, unbuilt: Line 1's north side at about its real length, one
straight piece per gap (63 rooms, under the graph's 64), stretched to each
station's spacing (`NORTH_STATIONS`' fourth value, metres centre to centre;
estimates, about 15.3 km; to replace with GTFS distances), and the train at
the real speeds (20.8 m/s, 0.9 and 1.35 m/s^2, 30 s dwell). Only the gaps
grow: tunnels, the twin bores' middles and the Davisville trench; stations,
flares, the bends and stubs keep their sizes. A baseline for load time,
memory and frame cost before finer rooms and the per-kind cache.
Measured in the headset: 15 to 17 ms a frame (about 45 fps), about the same
as before; rooms draw only what's near, so mostly one long piece at a time.

## Driving: today and with path metadata

Today one `FrameTick` handler in `ttc_line_1_route.mms` does it all, per
frame: phases waiting, dwell and moving; while dwelling a timer runs the
chime (`DOOR_CHIME_LEAD` before leaving) and the doors; leaving, it reverses
at Union and Finch or targets the next stop; moving, `speed = min(speed +
TRAIN_ACCEL dt, TRAIN_SPEED, sqrt(2 TRAIN_BRAKE remaining))` toward the next
stop's `d`, then dwell with the doors open on that station's side; `place()`
moves every car. The host sends its state about every 0.1 s; the peer steps
toward the host's target between samples.

Proposed: the path carries metadata along `s`, and the constraint drives by
it, so the per-frame motion leaves the script:

```mms parse-only
let line = Path.spacing(0.5) {
    points(path_points)
    // Points along the path: stops, signals, anything a script wants to hear about.
    marks([
        { s = 0.0 kind = "stop" name = "union" doors = "right" },
        { s = 612.0 kind = "stop" name = "king" doors = "left" }
    ])
    // Speed limits over ranges of s (curves, Rosedale, Hogg's Hollow).
    limits([{ from = 80.0 to = 240.0 speed = 11.0 }])
}
let rail = PathConstraint.path(line).at(0.0).bogies(10.0).max_speed(20.8).accel(0.9).brake(1.35)

on(rail, "PathMarkReached", fn(event) { /* event.mark: open the doors, chime */ })
rail.go_to_mark("king")   // accelerate, keep under the limits, brake to stop on it
rail.hold()               // stay stopped (doors open)
```

- Signals are advice, not commands: the marks and limits are inputs the
  vehicle's driver may follow or ignore. `PathConstraint` takes commands (a
  target speed, or throttle and brake, or "go to this mark"); a built-in
  automatic driver follows the signals, and a person can override and drive
  by throttle, ignoring them (the Line 1 console's override does this today
  in script: `set_manual`, `state.throttle`).
- The constraint plans its speed each step: up to `min(max_speed, limit at
  s)`, braking ahead of a lower limit or the target mark so it meets it, as
  the script's formula does today for stops only.
- `PathMarkReached` (and passed marks while moving) goes to scripts as an
  event; the dwell, doors and chime stay script decisions, run on events
  and timers, not per frame.
- Multiplayer sends `s`, speed and the target mark; a peer's constraint
  plans the same motion, so following needs no per-frame script either.
- `line.marks()` / `line.mark(name)` read them back (station building can
  place stations from the same marks).

## Slices

1. Path and "show paths":
   - `Path` component (segments or points, `spacing`, `up`), samples built
     at load, and the queries (`length`, `frame`, `frame_at_t`, `sample`,
     `sample_count`, `frames`, `closest`).
   - Editor: a "show paths" row in the settings panel draws each path as a
     pink emissive tube, straight runs between samples (or authored nodes).
     Built when the row turns on, removed when it turns off (the editor
     costs nothing when closed).
   - Line 1 authors its path from the same pieces as `line_point`; check by
     eye that the tube runs down the existing track through Union, the
     flares, the bend and the bores.
   - Tests: arc-length spacing on a straight and an arc; `frame` matches an
     analytic arc within the chord error; `closest` on and off the path.
2. Track built from the path:
   - The route's track, tunnel pieces and fittings placed at load from
     `line.frames(...)` instead of `line_point`; verify against the slice 1
     tube and the old build.
3. PathConstraint with Velocity:
   - The rail system, `PathConstraint` (`path`, `at`, `bogies`, `follow`,
     `s`, `speed`, `stop_at`), stepped before the carry.
   - The route's train: Velocity plus Acceleration per car, the station
     logic on `stop_at`; `place()` and the per-frame motion removed.
   - Validate as item 10: three cars through the bend and bores stay on the
     path and evenly spaced over many round trips; stops land on their marks
     at 45, 60, 90 and 144 fps; a rider through the bend doesn't jitter;
     networked clients agree on `s`. Tests: a car posed by its bogies on an
     arc (a chord), coupled spacing over many steps, `stop_at` lands on s.

Later: the array bake operator, two rails, derailment, junctions.

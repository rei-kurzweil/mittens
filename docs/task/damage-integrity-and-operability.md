# Damage integrity, removed volume, and operability

Status: proposed, 2026-11-24. Not started. Depends on
[damage impacts without ECS churn](damage-impacts-without-ecs-churn.md): damage
must arrive as a queued engine signal, not a temporary component per hit,
before anything else consumes it.

Related: [collision contexts and vehicle carry](collision-contexts-and-vehicle-carry.md),
`assets/components/fire.mms` / `smoke.mms`, `destroyable_system.rs`.

## Outcome

Any object can keep track of how damaged it is, whether or not CSG can cut
it. Scripts hear about it at thresholds (no per-frame polling) and decide what
it means: a truck's engine block smokes at half integrity, burns at a quarter,
and blows up and despawns at zero; a wheel that has lost enough of its volume
stops driving; a mostly destroyed prop despawns with an explosion.

## What exists today

- `Damage.at(point, radius, amount)` is consumed only by `Destroyable`
  owners: per-surface damage cells, and cuts once a cell passes the threshold.
  Objects without `Destroyable` (the pickup's open lower cabin, any part
  excluded from cutting) ignore damage entirely.
- `Solid::volume()` (`csg_mesh.rs`, manifold) exists but is used only in
  tests. Cuts replace chunk solids; nothing sums what is left.
- No damage or cut events reach MMS.
- Fire and smoke: `fire.mms` (a burning material plus a bounded smoke pool,
  updated by the caller) and the rocket exhaust materials.

## Delivery: one damage queue, no components

Today each `Damage.at(...)` spawns and removes a `DamageComponent`, which
changes the world's query revision and makes the next collision-index sync
revisit every collidable, once per hit. The prerequisite ticket replaces that
with a damage intent into a reusable queue drained once per frame. Integrity
reads that same queue (or the destruction system forwards per-target results
from it); it never adds its own damage path or per-hit components.

## Who owns the state

The damage itself lives where it lands: a Destroyable surface's sparse damage
map (its per-cell damage) is already the record for cuttable parts, and a
per-part hit counter is the same thing for parts that can't be cut. What that
damage *means* (smoking, a dead wheel, a wrecked engine) is owned by the
vehicle: a vehicle-level damage state that reads its parts' maps and keeps
operability, rather than a separate operability component per part.

## First version: damage only (decided 2026-11-24)

Track integrity by damage received, not by removed volume. A part's
integrity falls by the damage that lands on it (Destroyable surfaces already
sum per-cell damage; uncuttable parts count hits from the same queue), and
crossing a named threshold emits one event. Removed volume stays a later
option for parts that need "how much is physically left".

## Implemented (2026-11-24, pending a build)

- `Damage.at(...)` from scripts queues an impact on the world
  (`World::queue_damage`) and returns an inert value: no component, no
  topology or query-revision change, so no collision-index refresh per hit.
  Damage components nested in authored trees still work as before.
- `Integrity.max(n).reach(m).threshold(name, fraction)`: after the
  destruction system drains the frame's impacts, `integrity_system` lowers
  every enabled Integrity whose parent transform is within `reach` (plus the
  impact radius), and emits one `DataEvent` named after each threshold it
  crosses, on the Integrity component. MMS: `fraction()`, `repair()`.
- Pickup front wheels (2026-12-03, unbuilt): `pickup_damage.mms` keeps
  each wheel's state, not just a count. Without both front wheels (0 and 1;
  forward is -Z) the truck neither drives nor steers and only brakes
  (`drivable()`); a dead rear wheel still costs a quarter of traction.
  `operable_wheels()`, and `set_on_drivable_changed(fn(drivable))` for an AI
  driver or scene. Per-wheel native drive flags (below) are still to do.
- Readout and balance (2026-12-03, unbuilt): `truck_damage_readout.mms`, a
  top-down outline per part (engine, roof, doors, bed, wheels over the body)
  with a gaussian glow (one instanced splat draw, colour per instance): blue
  intact, green, yellow, red, flashing red/black within 15% of failing,
  black when dead; glow brighter with damage. Beside the pickup's gauges,
  polled at 4 Hz only while someone drives. Panels (doors, roof, bed) got
  readout-only Integrity of PANEL_HP 16 (one cut's worth); the engine is
  4.5 times that (72) and reaches over the whole hood and grille (before,
  60 with a 0.7 m reach round one point, so most front hits missed it). A
  dead wheel's tire and rim are hidden (`set_on_wheel`), back on repair.
- Wrecked versus immobile (2026-12-03, unbuilt): doors 24 HP, bed 32, engine
  4.5 times a door (108). The bed fails at 20% and takes both rear wheels.
  Each dead wheel's corner drops to the spring's shortest length in the
  hydraulics pose (`pickup_ride_height.set_dropped`, kept through
  adjustments, resets and remote ratios), so the body tilts onto it, and
  adds a quarter of drag: the native drive's `Acceleration.set_drag(0..1)`
  slows the chassis along the ground (6 m/s^2 at full drag) and weakens its
  acceleration and top speed. Without both front wheels the truck can't
  drive or steer itself but isn't wrecked or respawned and isn't held by
  the brake (it can be pushed); only a wrecked engine holds the brake.
  Revised: bed 40 HP; a destroyed bed also makes the truck immobile (not
  wrecked, riders stay); rear wheels lost with the bed intact still tilt
  and drag (it crawls). Scraping physics proper (a tilted contact shape
  dragging on the ground) isn't feasible with today's upright collision
  approximation; drag plus the tilted visual pose stand in for it.
  Revised again (2026-12-18): the bed has 120 HP (three times 40) and, at
  20%, still takes both rear wheels, but no longer immobilizes the truck;
  only the front pair and the engine stop it. The rear wheels have 60 HP
  (the front 30), so they don't fail first while the bed looks intact;
  losing them still tilts and drags the back (it crawls).
- Two measures, kept apart: `Destroyable.threshold` (16 on the pickup) is
  per ~12 cm cell, how much one spot takes before a chunk is cut (4 plasma
  bolts, 2 rockets); Integrity HP is a part's total, holed or not, before it
  stops working.
- Damage has no kind yet; shields and health stay MMS rules. An optional
  kind tag on `Damage.at` (energy, explosive) could let parts weigh hits.

## Two measures, one component

1. **Hit integrity** for anything: an `Integrity` component (working name)
   with `max` and `current`, fed by `Damage` spheres that overlap its zones
   or bounds. Works on uncuttable parts (an engine block) and on cuttable
   ones alike.
2. **Removed volume** for cuttable parts: when a `Destroyable` partitions a
   surface it records the starting volume (sum of chunk solids); each committed
   cut subtracts the changed chunks' volume difference, so only changed chunks
   are measured. The fraction remaining feeds the same `Integrity` when the
   part asks for it (`Integrity.from_volume()`).

Either way the state lives in one place, on the part, and MMS sees:

- `integrity.fraction()` / `remaining()` for reads;
- `IntegrityChanged { fraction }` events, throttled to threshold crossings;
- named thresholds: `Integrity.max(100).threshold("smoking", 0.5)
  .threshold("burning", 0.25).threshold("wrecked", 0.0)`, emitting
  `IntegrityThreshold { name }` once per downward crossing (and upward on
  repair, if repair exists).

## Operability

Whether a part still works is a decision on top of integrity, so it belongs
with whatever uses the part, not in the destruction system:

- **Wheels:** the vehicle script listens for a wheel's "inoperable" threshold
  (say, under 50% volume left) and tells the drive. The native drive needs a
  per-wheel `operable` flag (`Acceleration.set_wheel_operable(wheel, bool)`)
  so a lost wheel stops contributing traction and steering, and the chassis
  sags or drags on that corner.
- **Engine:** "wrecked" stops the drive entirely (`set_control_input` ignored,
  or throttle clamped to zero), ejects seated riders (`Rider.set_enabled`-like
  release on the vehicle side), and plays the explosion and despawn.
- A general `Operable` flag component is worth adding only if several
  systems need to query it; start with vehicle-script state.

## Smoke and fire on damaged parts

- "smoking": attach a smoke source (`smoke.mms`) under the engine block,
  world-rooted pool like `fire.mms` recommends, so the trail streams behind
  a moving truck.
- "burning": swap to `fire.mms` (burning material + smoke), or a flame
  material like the rocket exhaust.
- Both need a time input. `fire.mms` takes `update(dt)` from the caller;
  run it only while burning (one FrameTick binding added at "smoking",
  removed at "wrecked"), or move it to animation-driven material time once
  that exists.
- More hits while burning bring "wrecked" sooner; that is just integrity
  continuing to fall.
- Burning down (done): `Integrity.burns_below(fraction, rate)`. Below the
  fraction the part loses `rate` of its max integrity per second, natively
  (integrity_system::burn, its own `burning` update phase; only parts below
  their line do work), until it reaches 0 and crosses its remaining
  thresholds ("wrecked"). `repair()` lifts it above the line and the burn
  stops; `integrity.burning()` reads it. Like StarCraft's damaged Terran
  buildings, a fire is a timer, so it never keeps costing smoke and flame
  forever. `core_damage.mms` (the pickup's engine block, the display car)
  burns at 30% and burns down in 10 s (BURN_RATE 0.03); fuel tanks can use
  the same, faster.

## Plan

0. Prerequisite: damage impacts as a queued signal (no components).
1. `Integrity` component: max/current, thresholds, MMS reads and events;
   fed from the damage queue for anything overlapping its zones (not only
   Destroyable surfaces).
2. Destroyable volume accounting: starting volume at partition, per-cut
   volume deltas, `Integrity.from_volume()` binding.
3. Pickup: a vehicle damage state that owns operability, reading its parts:
   engine block integrity (smoking/burning/wrecked) and wheels' volume-based
   inoperable thresholds.
4. Drive: per-wheel operable flag; wrecked stops the drive and ejects riders.
5. Smoke and fire attachments on thresholds; explosion and despawn on
   wrecked (reuse `player_death`'s burst for the explosion).
6. Tests: a part with no Destroyable loses integrity under Damage; volume
   fraction falls after cuts; thresholds fire once; a wrecked truck stops.

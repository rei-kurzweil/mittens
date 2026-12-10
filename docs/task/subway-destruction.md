# Subway Station: blasting through walls and doors, dents, falling-apart pickups

Date: 2026-12-02

Part of [the Subway Station map](subway-station-map.md).

## Current work

Keep the main station routes walkable through ordinary firefights while
letting players carve cover. The two halls, stairwell and upper approach
now use 24 damage per cell for floors, platforms and landings, 2 for walls
and pillars, and 3 for ceilings. The lower ceiling and upper floor use
separate layers where they cross. Radio Tower and Radio Morning share this
station builder.

The machine pistol needed an explicitly raycastable collider on each
pillar in the combined draw batch. The destruction-system change handles
publication after a successful cut by removing the intact source from
the retained draw batch.

Five targeted tests passed. They check pistol dents, wall, pillar and
ceiling cuts, a floor holding at 23 damage and carving at 24, and loading
Subway Station and both radio scenes. The next playtest is to shoot the
hall surfaces in XR and walk the platform and stairs after the cuts.
These changes are in the working tree. The earlier geometry and radio
scene baseline is on `origin/main` at `5d5ca519`.

## Outcome

- A plasma rifle (player's or NPC's) blasts holes through the stations' and
  tunnels' walls, the security wing, doors and the blast doors.
- Blast doors take many hits: each hit only dents the surface (a shallow
  cut), and only enough dents breach it.
- A destroyable primitive that has lost more than a third of its volume is
  removed outright (render and collision), leaving no slivers to snag on.
- On the pickups: once the bed is destroyed enough, the two rear wheels
  come off, fall and despawn.

## What exists

- `Destroyable` (docs/task/sakura-runtime-destruction.md): static boxes
  opted in per piece or per section, a sparse damage map per surface, CSG
  cuts (manifold) once a cell's damage passes `threshold`, debris, budgets.
  Requirements: each cube with its box collider under the same transform;
  CombineMesh batches with `keep_transforms`.
- `Damage.at(x, y, z, radius, amount)`: plasma bolts call it (radius 0.45,
  `apply_plasma_impact`), so walls marked Destroyable already take plasma
  holes.
- `Integrity` (`max`, `reach`, named thresholds as DataEvents): the pickup's
  engine and wheels already use it (`pickup_damage.mms`).
- Imported rigid meshes: geometry-only worker cuts (slice 4a of
  geometry-aware-runtime-destruction).

## Follow-up organization

Separate hall architecture and stair geometry in `subway_loop_stations.mms`
while retaining one initial render batch per surface group. Keep the damage
fixtures together if `subway_station_tests.rs` is split. Verify portal and
stair openings, undamaged draw counts, and collision after async cut
publication.

## Plan

1. **Destroyable walls (MMS).** The station, tunnel and security-wing
   builders draw each wall cube in a CombineMesh and its collider in a
   separate tree; Destroyable needs them together. Rebuild them as sections
   (a Destroyable marker per wall run, cube and collider per piece,
   `CombineMesh.keep_transforms`), and make the tunnels' walls thicker pieces
   (about 1 m, shorter runs) as asked earlier. Floors use a higher threshold.
2. **Doors.** Ordinary doors: Destroyable like walls. Blast doors: a high
   threshold plus dents (3).
3. **Dents (engine).** A Destroyable option such as
   `Destroyable.threshold(t).dent(depth)`: below the breach threshold each
   hit cuts a shallow cap (the damage sphere flattened along the hit
   surface's normal, at most `depth` deep) instead of the whole sphere; the
   damage keeps adding up per cell and the full cut happens at `threshold`.
   Worker change: the cutter shape per hit, not new systems.
4. **Lose a third, lose the piece (engine).** Track each authored
   primitive's starting volume (`Solid::volume()`, summed over its chunks,
   recorded when it's first partitioned) and subtract each committed cut's
   change. Below a fraction (`Destroyable.remove_below(0.67)`), retire the
   whole primitive's render and collision and throw its remains as debris.
   Report it as an event so scripts can react (the truck's wheels).
5. **Rear wheels (MMS).** Give the pickup's bed an `Integrity` (or listen
   for (4)'s event on the bed's pieces); at its threshold hide the two rear
   wheels in the model, mark them inoperable (traction), and drop two loose
   wheels with the truck's velocity and gravity that despawn after a few
   seconds. The truck sits on its rear axle (ride height).
6. **Sync.** Damage is applied on each player's machine from the hits it
   sees; plasma impacts are already shared (`shared_impact`), so holes
   match. Blast-door breaches and the wheels coming off travel as events
   from the host.

## Decided

- **Blast doors take at least 30 s of firing to breach, not counting the
  overheat vents** (2026-12-02), so with venting it takes about a minute of
  real time. Firing, the rifle averages about 6.5 bolts a second (it spins
  up from 4.9 to 7), so 30 s of firing is about 195 bolts at 4 damage each;
  with its spread, the cell at the aim point takes about 60% of them. So the
  breach threshold is per cell and set to about 480 (about 120 bolts on one
  cell); every hit before that dents. Overheating (12 shots within 2 s, then
  a 2 s vent) stretches it: about 1.8 s of firing per 3.8 s, so roughly 63 s
  of holding the trigger. Machine pistols dent too and take far longer.
- **A damaged door stays damaged.** Damage maps don't decay and cuts don't
  heal. But the doors and walls under the mountain are part of the inside
  group, rebuilt fresh each time a player comes back in, which would repair
  them. So the blast doors move out of that group (they're always loaded;
  three slabs cost little), and walls keeping their holes needs the subtree
  rendering switch (hide the group instead of removing it), or a log of
  impacts replayed on rebuild.

## Questions

- Which walls: everything under the mountain, or the stations and security
  wing first (the tunnels' rebuild into thick pieces is the bigger job)?
- The third-lost rule: for every Destroyable, or opt-in per part (trucks)?

## Subway car and pickup first slice

- The car uses breakaway fixtures for window panes, wall panels, and six
  roof panels. Each fixture owns its render geometry and rider collider.
  Panes take 3 accumulated damage and opaque panels take 6. The floor and
  running gear stay. The opaque shell remains one retained CombineMesh
  output after a panel disappears. The glass keeps its per-pane draws
  for transparency sorting.
- The sparse damage map counts hits. Its sample cells have no mesh of
  their own. The CSG grid's chunks have solids, raycast proxies, and
  collision geometry or shared intact blocks. Empty chunks retire those
  resources. The worker batches the surviving geometry, and stable
  indices keep pending worker results valid.
- `Destroyable.remove_below(0.67)` also retires a chunk below 67 percent
  of its original volume. An imported primitive is treated as one chunk.
  Pickups opt in for their destroyable geometry. Imported panels need
  closed CSG-compatible solids. The truck's independent movement proxies
  and wheel/suspension lifecycle still need follow-up.
- Validation includes checking the car's opaque instance count and
  collision rays before and after damage. GPU frame time and overdraw
  still need an in-scene capture on the target hardware.

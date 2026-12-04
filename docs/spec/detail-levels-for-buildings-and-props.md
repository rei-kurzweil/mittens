# Detail levels for buildings and props

Status: decision tracker. One level is built: the far boxes (L2, below).
The rest are proposals to settle here before building them. Mark each
decision **Decided**, **Proposed** or **Open**, and keep the reason next to
it.

Applies first to what stands outside on `examples/subway-station.mms`:
pool buildings, small houses, low-rise buildings and sakura trees. The
same ladder should fit other props later, such as vehicles, the train and
station fittings.

## The ladder

Each thing has four levels. Three of them are the usual "simpler with
distance" kind. The fourth is the opposite: more detail than today's
full version, for when you're inside the thing.

| Level | Name | When | Holds |
|---|---|---|---|
| L+1 | Inside | You're in it (or one room away) | Everything in L0, plus interior detail that L0 doesn't have: furniture, fittings, interior lights, signage, clutter |
| L0 | Full | Near, outside (today's version) | Today's full model: facades, windows, trim, stairs, roof |
| L1 | Simplified | Mid distance | One combined mesh per thing: the outer shell with windows painted or inset as flat panels; no interiors, trim pieces or per-floor sections |
| L2 | Boxes | Far | A few flat coloured boxes in one combined mesh (built: `assets/components/far_stand_in.mms`) |

Past L2 a thing could draw nothing, but the subway map is small enough
that nothing needs to vanish yet. **Proposed:** no "nothing" level for now.

## How each level is switched

- **L0, L1 and L2: distance.** **Decided:** the `LOD` component
  (`docs/task/level-of-detail.md`). Its levels are children of the
  thing; they are switched by drawing only, measured from the headset
  (or window camera), with hysteresis.
- **L+1: being inside.** **Proposed:** the room graph, not distance. A
  building's interior is one or more rooms in `room_graph`. Their views
  hold the L+1 detail and are drawn while the room is within
  `load_distance` of the player, or the `view_from` viewpoint. The graph
  already does this underground; distance alone would draw interiors
  through walls from the street.
  - **Open:** should L+1 be built only on the first visit (as
    `on_load` builds the pool hall), or up front? Building on visit saves
    memory and load time, but can hitch on the first entry.
  - **Open:** does L+1 replace L0's interior surfaces, or add to them?
    Adding is simpler. Replacing allows nicer interior materials, but
    doubles the shell.
- **Nesting.** An `LOD` inside another's level only counts while that
  level is drawn. So L+1 interior props can have their own small LODs
  inside a big room without extra cost outside.

## Distances

Starting points; tune them with the perf readout's recordings.

| Thing | L0 → L1 | L1 → L2 | L2 now | Radius |
|---|---|---|---|---|
| Pool building (14 × 12 m, 2–3 storeys) | 40 m (Proposed) | 90 m | 90 m (Decided, built) | 10 m |
| Low-rise (16 × 10 m, 3 storeys) | 40 m (Proposed) | 90 m | 90 m (built) | 10 m |
| Small house (8 × 7 m) | 30 m (Proposed) | 90 m | 90 m (built) | 9 m |
| Sakura tree (about 6 m) | 25 m (Proposed) | 60 m | 60 m (built) | 6 m |

**Open:** keep a fixed distance per thing, or scale it by size? Fixed is
easier to reason about with this few kinds.

## Per thing

### Pool building
- **L+1:** tiled pool interior: changing benches, lockers, lane ropes,
  ceiling lights (one point light per cluster, see below) and wet-floor
  signs. Rooms per floor in the room graph.
- **L0:** today's `pool_building(... full_detail = true, per_floor = true)`.
- **L1:** **Proposed:** the existing `full_detail = false` path may already
  be close (it skips the lower floors' detail); check it before writing a
  new one. Otherwise: shell plus window bands as flat dark panels.
- **L2:** a white box and a parapet band in the trim colour (built).
- **Open:** these buildings are destroyable (`destroyable_section`). L1
  and L2 don't show damage. Options: rebuild L1 on damage, or keep L0 from
  the moment a building is damaged.

### Low-rise and small house
- **L+1 (low-rise, built):** `buildings/apartment_floors.mms`, enabled
  with `low_rise_building(..., { apartments_for = player })`. Each storey
  holds a back corridor (with the stair) and two apartments, each with a
  hallway, a main room (sofa and kitchen sink) and a bedroom (bed). The
  plan uses fractions of the building's width W and depth D: corridor
  D/5, hallway D/8, bedroom W/4, lobby W/8, party wall W/16 off centre.
  The building has its own `room_graph` (load distance 2):
  - "outside" is a big box linked to nothing;
  - "near" is the building plus 4 m round it, and loads every room (`with`);
  - then a corridor per floor, and each apartment's hallway, main room and
    bedroom.

  So an interior is drawn only while the player is in or beside it, and
  kitchen faucets poll only while their room is loaded. Interior walls
  keep their collision either way.
- **Small house L+1:** still to do (one room plus a bedroom).
- **L1:** shell with roof; windows as flat panels.
- **L2:** a wall box and a roof slab (built).

### Sakura tree
- **L+1:** none. There is no inside; L0 is the top level.
- **L1:** **Proposed:** a trunk and three or four blossom blobs (low-poly
  spheres or boxes) in the blossom material, one combined mesh, no
  per-cluster cutout leaves.
- **L2:** a trunk and one blossom box (built).

## Furniture

**Decided:** primitive stand-ins in `assets/components/furniture/`, to be
replaced by GLB models with the same origin, facing and sizes. Every size
is a multiple of 5 cm:

| Asset | Size (m) | Origin and facing |
|---|---|---|
| `sofa.mms`: loveseat | 1.80 x 0.90, seat 0.50, back 0.85 | Floor, footprint centre; faces +Z |
| `sofa.mms`: three_seat_sofa | 2.50 x 0.90 | Same |
| `sofa.mms`: sectional | 2.50 x 1.60 (chaise on the right) | Centre of the 0.90 m main part |
| `bed.mms` (double / single) | Frame 1.70 x 2.15 / 1.10 x 2.15, mattress top 0.55, headboard 1.10 | Floor, frame centre; head at -Z |
| `pillow.mms` | 0.50 x 0.15 x 0.35 | Its centre, on what it lies on |
| `blanket.mms` | Covers the given top, drops 0.25 | Middle of its head edge on the mattress top |
| `kitchen_sink.mms` | 1.80 x 0.60 x 0.90, basin 0.60 x 0.40 x 0.20 | Floor, centre; back at -Z |

Sofas are black leather. The kitchen sink is stainless steel (the pool
rails' chrome matcap, a little darker) with the shared chrome faucet.
Washrooms keep their own basins (`sink_counter.mms`,
`washroom_fixtures.mms`).

## Floor grids

**Decided:** every apartment floor has an alignment grid
(`grid_surface_material`, 0.25 m lines) just over its slab. The grids are
hidden by default, so they cost nothing; `building.show_grids(on)`
switches them. **Open:** where to toggle them from: the editor, a debug
panel, or a key.

## Rules for every level

- **Collision.** **Decided:** collision belongs to L0 (or outside the LOD)
  and stays while any level is drawn. L1 and L2 have none. L+1 props'
  collision lives in their room and goes with it.
- **Materials.** **Decided:** stand-in levels share materials across
  things (one material for every L2 box). Each thing's level is one
  combined mesh, so a level is one draw per material.
- **Lights.** **Decided:** no point light per fixture. One per cluster
  of fixtures, and only in L+1 rooms that are loaded. **Open:** baked
  lighting for interiors, which would remove most point lights entirely.
- **Android.** **Decided:** generic custom materials only (AGENTS.md);
  stand-ins use the shared anime surface or a generic material, never a
  legacy pipeline.
- **Networking.** **Decided:** levels are chosen per viewer, locally;
  nothing about them is shared over the network.
- **Scripts.** **Proposed:** L+1 props that animate or run scripts
  (doors, fans, screens) pause while their room isn't loaded, the same
  rule as hidden mittens skipping their effects.

## Measuring

Use the perf readout's record button on the same walk (street, then
inside a pool building, then the far end of the map) before and after
each level lands. Compare `drawn`, `renderables`, `gpu_ms`, `record_ms`
and `worst_frame_ms`. A level is worth keeping when it cuts drawn
renderables or GPU time at its distance without visible popping.

## Decision log

| Date | Decision | Why |
|---|---|---|
| 2026-12-04 | L2 boxes for pool buildings, houses, low-rises (90 m) and trees (60 m), built with `far_stand_in` | Far buildings were drawn in full detail; boxes are one draw each |
| 2026-12-04 | L+1 (inside) is switched by the room graph, not distance | Distance would draw interiors through walls |
| 2026-12-04 | Low-rise apartments: a room graph per building ("near" loads it all, "outside" nothing); plan in fractions of W and D | Load when someone is inside or very close; easy-to-read floor plans |
| 2026-12-04 | Track: 40 m segments; full, rails only (40 m), grey strip (120 m), nothing (300 m); ballast not switched | `trains/railroad_lod.mms` |
| 2026-12-04 | Furniture sizes in 5 cm steps, origin on the floor at the footprint centre, facing +Z | So GLB models can replace them one for one |

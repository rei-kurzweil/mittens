# Level of detail (LOD)

Status: `LOD` (src/engine/ecs/component/lod.rs) and `LodSystem`
(src/engine/ecs/system/lod_system.rs) built. Users: the Subway Station's
railroad (assets/components/trains/railroad_lod.mms: 40 m segments, full,
then rails only from 40 m, a grey strip from 120 m, nothing from 300 m)
and the far stand-ins for its buildings and trees
(assets/components/far_stand_in.mms). The levels for buildings are
tracked in docs/spec/detail-levels-for-buildings-and-props.md.

## Goal

Draw a simpler version of something, or nothing, when it is far from the
viewer: the railroad's sleepers first (thousands of boxes, combined per
stretch), then trees, buildings and the back line's trestle.

## Authoring

Each level is its own component tree: a far level is usually built
differently (fewer, merged or longer pieces), not the same tree with some
parts hidden. The LOD's own body is the full detail (level 0); the
simpler levels are `LOD.level` children inside it, each with the distance
it's drawn from:

```mms
LOD {
    railroad_track(...)                          // full detail, to 40 m
    LOD.level(40.0) { railroad_rails_only(...) }  // from 40 m
    LOD.level(150.0) {}                           // nothing from 150 m
}
```

Level 0 is everything in the body except the `LOD.level` children.
`LOD.hysteresis(m)` (default about 5% of each distance) stops a level
flickering when the viewer stands on a boundary.

### Nesting

An LOD inside another LOD's level is that level's detail (hierarchical
LOD): a building whose full version holds LODs for its windows and
fittings. The inner LOD only counts while the outer one shows the level
it's in. Further out, the outer LOD's simpler level replaces the whole
subtree, inner LODs included. That falls out of the render switch, which
hides whole subtrees. The system also skips measuring LODs under a hidden
level or room, so nested ones cost nothing while the outer is simplified.
Coming closer, the outer LOD reveals its detail and the inner LODs in it
start at whatever level their own distance gives (usually a far one),
then refine as you come on. An inner LOD picks its level in the same
frame it's revealed, never showing a stale or full level for a frame
first.
An inner level farther than the outer level 0's own distance could never
show; the system warns once and treats it as that distance.

### Why children rather than an argument

The suggestion was `LOD.detail(-1, T { simpler }) { regular }`. The
evaluator already handles a component expression passed to a script
function: when it lands bare in a component body it's built there
(`CeChild::Spawn`). It only fails when it reaches a host call or a
constructor (`attach`, or a builtin like `LOD.detail(...)`), because
constructor arguments are transport values and a component tree isn't
one. Levels as children:

- need no language change;
- keep each level's tree visible to the editor and the scene tree like
  any other child;
- let one LOD have any number of levels.

If arguments are still wanted later, the language change would be: a
component expression passed as a call argument registers as a live,
detached component, as `let` already does
(`register_live_component_value`). That would make one rule for every
inline component and remove the "bind with `let` first" gotcha. It is a
separate decision, because passing the same expression twice would then
move one component instead of building two.

## Engine

- `LodComponent { hysteresis }` on the LOD node. Each `LOD.level` child
  is a `LodLevelComponent` holding its distance. Level 0 is the LOD's
  other children, switched together.
- `LodSystem`, after transforms:
  - measures the distance from the viewer (the HMD in XR, the camera on
    desktop) to the LOD's world bounds, or to its origin when it has no
    bounds;
  - picks the level;
  - when the level changes, uses the existing render switch
    (`World::set_subtree_rendered`) to show that level's subtree and hide
    the others.

  Levels stay built: switching is a visibility change, not a rebuild.
- **Cost:**
  - Each switch bumps the hidden-set revision. That rebuilds the hidden
    set, which walks every hidden subtree.
  - Switches are rare with hysteresis, but a long track has many LODs.
  - Measure with the profiler first. If switching shows up, keep a
    per-LOD hidden mask in `VisualWorld` instead of the shared set.
  - Distance checks run every frame for every drawn LOD (a distance and
    a child scan each), so a revealed inner LOD can pick its level in
    the same pass. If many LODs make that show up, cache each one's
    levels on rebuild, then round-robin the ones that aren't near a
    boundary.
  - The order (outermost first) is rebuilt whenever the world's
    topology changes, which includes every spawned projectile. Cheap
    for tens of LODs; watch it with hundreds.
  - In XR the distance is from the rig's origin (the play space), not
    the head: a few metres at most, small next to LOD distances.
- **Collision** isn't part of a level. Hidden subtrees keep their
  collision, so a zone in two levels would collide twice. Collision and
  destruction stay outside the LOD.
- **Room graph:** an LOD inside a room's view is hidden with the room, and
  its own choice applies only while the room is drawn.
- **Android:** same component. The renderer only sees which instances are
  drawn.

## The railroad

- `railroad_track` and `railroad_arc` are one combined mesh per stretch,
  so the line has to be cut into stretches (say 30–40 m) for near and far
  to differ along it. `subway_line_segments` already splits it; the
  straights need splitting too.
- **Level 0:** as now.
- **Level 1:** rails as two long boxes, and the sleepers as one flat dark
  strip under them, two or three boxes per stretch instead of about 50.
- **Past about 300 m:** the strip only, or nothing.
- The ballast and walkways are already a few big boxes, so they don't
  need levels.

## Validation

- A scene test:
  - an LOD with two levels and a moved viewer;
  - an LOD nested in another's level 0, hidden when the outer one
    simplifies, whatever its own distance says;
  - check which subtree is hidden at each distance;
  - check hysteresis at a boundary;
  - check that collision under a hidden level still collides.
- **On the headset:** the station run with `MITTENS_PROFILE=1` and a
  whole-frame benchmark, before and after, on the terrace looking along
  the line.
- Look for popping at level boundaries. If it's visible, a short
  cross-fade is a later step; it needs opacity on both levels for a
  moment.

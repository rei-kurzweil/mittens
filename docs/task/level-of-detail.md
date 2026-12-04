# Level of detail (LOD)

Status: design, not started. First user: the Subway Station's railroad.

## Goal

Draw a simpler version of something, or nothing, when it is far from the
viewer: the railroad's sleepers first (thousands of boxes, combined per
stretch), then trees, buildings and the back line's trestle.

## Authoring

Each level is its own component tree: a far level is usually built
differently (fewer, merged or longer pieces), not the same tree with some
parts hidden. The levels are written as the LOD's children, nearest first,
each with the distance it's drawn to:

```mms
LOD {
    LOD.level(40.0) { railroad_track(...) }          // full: to 40 m
    LOD.level(150.0) { railroad_rails_only(...) }    // to 150 m
    // Past the last level nothing is drawn.
}
```

`LOD.level(d) {}` with an empty body hides it from that distance on.
`LOD.hysteresis(m)` (default about 5% of each distance) stops a level
flickering when the viewer stands on a boundary.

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

- `LodComponent { levels: [distance], hysteresis }` on the LOD node. Each
  level child is a `LodLevelComponent` holding its distance.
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
  - Distance checks run at a few Hz, round-robin across the LODs, not
    every frame.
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
  - check which subtree is hidden at each distance;
  - check hysteresis at a boundary;
  - check that collision under a hidden level still collides.
- **On the headset:** the station run with `MITTENS_PROFILE=1` and a
  whole-frame benchmark, before and after, on the terrace looking along
  the line.
- Look for popping at level boundaries. If it's visible, a short
  cross-fade is a later step; it needs opacity on both levels for a
  moment.

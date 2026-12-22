# Destroyable debris: fragment count and irregularity per surface

Date: 2026-12-22

Status: parked. Agreed shape below; not implemented. Related:
[damaged surfaces keep texture and AO](damaged-surfaces-keep-texture-and-ao.md),
[subway destruction](subway-destruction.md).

## Problem

A cut-out volume always breaks the same way
(`Solid::fragments_at_scale`, `src/engine/graphics/csg_mesh.rs`): three
slabs along its longest axis (at the drawn scale), and with the
`detailed_destruction` graphics setting on and a blast, each slab in
thirds again (`csg_system.rs`, up to 9 pieces). A blast's cut out of a flat
panel is roughly a disc, so the two end slabs are mirror images: same size,
outline and paint, launched together. In play they read as duplicated
pieces (they aren't: the removed volume is one solid, a thick panel included,
and its pieces conserve its volume, `tests/csg_pickup_glb.rs`).

Nothing lets an author say how a surface breaks, and the detail setting
switches between two fixed patterns instead of setting a count.

## Outcome

```mms
Destroyable.threshold(3).fragments(6).irregularity(0.6)
```

- `fragments(n)`: how many pieces a cut-out volume breaks into. Default 3
  (today's count).
- `irregularity(r)`, 0..1: how far the split planes tilt and shift from
  even, parallel slabs. 0 is today's straight thirds; about 0.5 chunky and
  uneven; 1 wild shards. Default 0.
- The split is seeded from the impact position (already shared between
  players), so each hit breaks differently but the same on every machine,
  with no extra network data.
- The pieces still add up to exactly the cut-out volume.
- The same count applies to bullet hits and blasts (today only blasts get
  the detailed split).

Examples: a truck panel `fragments(4).irregularity(0.4)`; a concrete wall
`fragments(8).irregularity(0.8)`.

## Graphics detail is a cap

`detailed_destruction` stays a boolean and becomes a cap on the authored
count:

- off: at most 3 pieces per cut, whatever the surface asks for;
- on: the authored `fragments(n)`.

Authors get exactly what they asked for on high settings; low settings stay
cheap. The setting is read when the cut is submitted, as now.

## Design sketch

- `DestroyableComponent`: `fragments: u32` (1..=32), `irregularity: f32`
  (0..=1), with MMS builders in `geometry_registry.rs` and validation errors
  like `remove_below`'s. Serialized like the other authored fields.
- `CutJob` / `MeshCutJob`: replace `detailed_debris: Option<[f32; 3]>` with
  `fragments: u32`, `irregularity: f32`, `seed: u64` and the drawn `scale`.
  `destroyable_system.rs` fills them: `fragments` capped by the setting,
  `seed` from the impact position (quantised, so float noise between
  machines can't change it).
- Splitting (`csg_mesh.rs`): repeatedly split the largest remaining piece
  by volume until there are `fragments` pieces, or until a split no longer
  makes progress. Each plane passes near the piece's centre along its
  longest drawn axis; irregularity tilts the normal by up to ~60 degrees
  and shifts the offset by up to a third of the length, both from the seeded
  random stream. Pieces below a minimum volume are merged back into a
  neighbour rather than spawned as specks.
- Seed: a small deterministic PRNG (no dependency on hash or iteration
  order) so both players' workers produce identical pieces.

## Not now

- `.seed(k)` per surface (two identical walls breaking differently from the
  same hit point). Hits rarely land on exactly the same spot; add it when
  something needs it.
- Merging one impact's volume across overlapping surfaces (box walls
  overlapping at seams each throw debris for the shared space). Separate
  change: it touches how one impact's cuts are queued and published.
- Voronoi-style fracture. Plane splits on the solid kernel are enough for
  the look and keep the cost bounded.

## Performance

- All splitting stays on the CSG worker; each split is two booleans
  against a half-space, so a cut costs about `2 * (fragments - 1)` booleans
  on the removed volume (small next to the cut itself).
- `MAX_DEBRIS` still bounds live debris; more fragments per cut retire older
  debris sooner.
- Cap `fragments` at 32; the default cap (setting off) is 3, today's cost.

## Validation

- Unit: for seeded splits, piece volumes sum to the input within 1e-5; the
  same seed gives the same pieces; `irregularity(0)` and 3 fragments
  reproduces the current thirds.
- `tests/csg_pickup_glb.rs` still conserves volume with fragments > 3.
- In play: a rocket on the pickup and on a subway wall shows uneven pieces
  with no mirror-image pairs; turning detailed destruction off caps the
  count at 3.
- Two players: the same hit throws the same pieces on both machines.

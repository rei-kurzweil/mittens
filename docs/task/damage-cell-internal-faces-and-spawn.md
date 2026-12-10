# Damaged surfaces: internal cell faces, and spawning inside a damaged floor

Date: 2026-12-06

Status: internal faces and intact-cell blocks landed (unbuilt); spawn open.

Related: [damageable-surfaces-csg-and-fragments.md](./damageable-surfaces-csg-and-fragments.md),
[damage-integrity-and-operability.md](./damage-integrity-and-operability.md),
[mesh-csg-operations.md](./mesh-csg-operations.md).

## What happens now

On a surface's first damage, `partition` (destroyable_system.rs) hides the
source and replaces it with a grid of `chunk_size` cells (1 m by default, up
to 512 per surface). Each cell is a closed unit cube under its own frame:
its own renderable (a cube, then its CSG result mesh once cut), its own
`Zone.cube` static collider (then a `TriangleMesh` of the cut result), and
its own `Solid` that blasts and dents subtract from.

Because every cell is a closed solid, two neighbours each keep the face they
share: every grid line inside the surface has two coincident faces facing
each other, inside the volume. Seen from inside a crater, through a cut, or
in wireframe, these are vertical fins down from each square's edges. Nothing
merges cells back into one mesh. The renderer draws them and the collider
has them; only their surface outside is right.

(The Subway tunnel's curved walls are a different case: separate 2 m cube
pieces, overlapping 6 cm, combined into one draw mesh by `CombineMesh`
(concatenated, not welded) and colliding as one static box each. No CSG.)

## Problems

1. **Internal faces.** Wasted triangles (two per shared face per cell,
   multiplied by cuts) and visible fins wherever a cut exposes the inside.
2. **Spawning inside the floor after damage.** After the platform floor was
   damaged, returning to the spawn put the player inside the floor. Not yet
   reproduced or explained. Candidates: the spawn point sits over a cut cell
   whose `TriangleMesh` collider (one-sided triangles) lets a capsule placed
   at its surface start inside it; or the respawn's teleport lands on the
   grid's seams between cell colliders.

## Proposed

1. **Drop shared faces.** When building a cell's mesh, leave out triangles
   that lie on one of its internal boundary planes (within an epsilon of
   the cell's ±0.5 face, not on the surface's outer faces) while the
   neighbour across that plane is not empty. A cutter that removes material
   on both sides of a boundary cuts both cells, and the exposed walls come
   from the cutter's surface, so a shared face is only ever seen when the
   neighbour is gone. When a cell becomes empty, rebuild its neighbours'
   meshes so their faces toward it come back. Colliders can keep the full
   faces at first (they don't render); measure whether dropping them too
   matters.
2. **Spawn.** Reproduce: damage the floor at the spawn, die or fall, respawn.
   Log the respawn root position, the cell under it (solid empty, cut,
   intact) and its collider kind. Then either move the respawn to the
   nearest supported point above it (a downward ray from above the spawn)
   or make the triangle collider depenetrate a capsule that starts inside.

## Landed (2026-12-06)

- **Intact blocks.** `csg_system::intact_blocks` covers a grid's intact cells
  (never cut, not empty) with few large boxes, grown greedily along z, then
  y, then x. A floor or wall one cell thick is a 2D grid of columns, so it
  becomes rectangles; a thick block gets 3D boxes.
- **Collision.** Intact cells have no zone of their own (`Cell.zone` is now
  an `Option`). Each block gets one static box zone (`Surface.intact_zones`),
  rebuilt after every cut; a cell gets its own zone on its first cut, which
  its cut geometry then replaces.
- **Drawing.** The worker's batched mesh draws each block as one box and
  each cut cell as its CSG mesh. Faces shared with a live neighbour are
  left out: a cut cell's triangles on a ±0.5 cell face with a live cell
  across it, and a block's face where every cell across is live (all open:
  one quad; mixed: a cell-sized quad per open cell).
- Imported surfaces (one cell, no grid) are unchanged.
- Tests: `intact_neighbours_draw_as_one_box`,
  `cut_neighbours_drop_the_face_they_share`,
  `intact_blocks_cover_every_whole_cell_once` (csg_system_tests.rs);
  destroyable_tests.rs follows the optional zone.

Not done: the per-cell invisible renderables used as raycast proxies stay
one per cell (they don't draw). Mixed block faces could merge their open
patches into rectangles too.

## Performance

All of it runs per cut, not per frame: the worker already rebuilds the
surface's whole batched mesh on each cut, so culling is per triangle three
plane tests and a grid lookup, and the blocks are one greedy pass over at
most 512 cells (also on the main thread, for the zones). Fewer triangles
upload and draw; fewer static zones enter the collision index.

## Validation

- Unit: two neighbouring intact cells produce no triangles on their shared
  plane; emptying one brings the other's face back; outer faces stay.
- Visual: blast a crater in the Subway platform; look into it from the
  side and in wireframe; no fins.
- Respawn after damaging the floor at the spawn: the player stands on top.

### Destruction runtime boundary

Separate cut-result publication and grid lifetime from impact discovery and
damage scheduling in `destroyable_system.rs`. Keep worker-side batching,
stable cell indices, and the transactional upload before publishing geometry.
Validate partial and complete retirements in both BVHs, and compare
worker time, render preparation time, and surviving instance counts.
## Moving surfaces and debris quality

Group impact scheduling and coordinate conversion together when splitting
`destroyable_system.rs`. Keep fragmentation on the existing bounded CSG
worker, with one pass over retained cells and the current draw and debris
budgets. Validate cuts on moving train panels, volume conservation, and
component and draw counts for both destruction detail settings.

Keep retained-batch source collection, GPU mesh lifetime, and AO replacement
together when splitting `combine_mesh_system.rs`. A moving car must reuse
its batch until a committed cut changes the sources. Check that a hole draws
and collides at the same place and that retired meshes release their slots.

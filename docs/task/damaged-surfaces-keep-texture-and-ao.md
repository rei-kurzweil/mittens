# Damaged surfaces keep their texture and AO on intact chunks; AO on textured rooms

Date: 2026-12-05

Status: proposed. Related: [AO baking](ambient-occlusion-baking.md) (slices 5
and 7), [AO re-bake after damage](damaged-ao-rebake.md),
[subway destruction](subway-destruction.md).

## Outcome

- The subway's security room, boiler room and vent shaft get baked AO, the
  textured rooms keeping their tiled concrete and pool tiles.
- Shooting a wall changes only the chunks the blast reached: they draw in a
  damaged material; every other chunk of that wall, and every other wall in
  the batch, keeps its texture and AO.
- Large flat areas whose AO is uniform cost (almost) no atlas texels, so a
  room-sized batch gets its resolution where the corners and contacts are.
- Bakes (atlas UVs, mesh and texture) are cached on disk.

## Today (2026-12-05)

- **Textured batches get no AO.** The baker only does case B (untextured
  `Texcoord0`); a textured batch is refused (`combine_mesh_occlusion.rs`:
  "texcoord0 on a textured batch needs albedo transfer"). The security wing
  and boiler room walls and floors are textured `CombineMesh` batches
  (concrete, `white-tiles-surface.png`). The vent duct is untextured
  (`subway_vent_duct`, anime surface) and can take AO now.
- **A hit box becomes a chunk grid drawn as one mesh.** On its first hit a
  `Destroyable` box is partitioned (`destroyable_system.rs` `partition`) into
  a grid of `chunk_size` cells, each a `Solid` with its own precise mesh for
  collision and raycasts. Only cells the blast reaches are cut. For drawing,
  every surviving chunk, intact or cut, is concatenated into **one** view mesh
  (`csg_system.rs` `batch_render_mesh`) drawn in one style
  (`destroyable_appearance.rs` `cut_appearance`):
  - with a cut material under the marker (the pickup until 2026-12-27; it
    now keeps its own paint, unbuilt), the whole view takes
    it and drops the texture, so intact chunks lose their texture too;
  - without one (the subway walls, `destroyable_boxes.mms`), the whole view
    keeps the batch's texture, but intact chunks are `Solid::box_between`
    cells whose UVs are a planar projection in the *cell's* frame, not the
    source box's UVs (to check on device: the tiling likely jumps at chunk
    borders).
- **A cut part loses its AO.** Since 2026-12-27 (unbuilt) the batch only
  stops drawing that part and the others keep theirs; before, the whole batch
  unpacked and lost it. See [AO re-bake after damage](damaged-ao-rebake.md).

## Design

### 1. Split each damaged surface's view into intact and cut

The chunk grid already says which chunks are damaged: a cell whose solid has
never been cut is still the intact box. Build two view meshes instead of one:

- **Intact view:** the never-cut chunks, drawn in the batch's own style
  (material, texture, AO texture). Their faces lie on the source box's faces,
  so their UVs can be derived from the source exactly:
  - `uv0`: the source box's face UVs, evaluated at the chunk vertex's
    position in the source box's frame (so tiling is continuous across
    chunks, as if uncut);
  - AO atlas UVs: each intact chunk face is inside a source triangle; map by
    that triangle's barycentrics into its atlas triangle. So intact chunks
    keep the batch's existing bake, no re-bake needed.
- **Cut view:** the chunks a blast has reached, in the damaged material
  (the marker's cut material, untextured; or the batch's texture with no AO
  when there is no cut material). Their AO comes back only through the
  re-bake in [damaged-ao-rebake](damaged-ao-rebake.md), if at all.

Cost: one extra draw per damaged primitive (two views instead of one), no
per-chunk draws. Chunks move from the intact view to the cut view at cut
commit, when the views are rebuilt anyway.

Damage resolution is the chunk: a hit near a chunk's edge turns that whole
chunk (default 1 m, 2 m on the subway floors) to the damaged material. A
smaller `chunk_size` trades more chunks (≤ 512 per surface) for tighter
damaged patches.

### 2. Batch unpack keeps AO on untouched parts

Written 2026-12-27, unbuilt: the batch no longer unpacks at all
([pipeline](mesh-baking-pipeline-review.md)). The plan was:

When a batch unpacks on its first cut, untouched parts keep their slice of
the batch's atlas-UV mesh and the AO texture instead of dropping it. The
split by triangle range is the same one damaged-ao-rebake step 5 needs, so
it lands once, there. Only the hit part goes through (1).

### 3. AO on textured surfaces: a second UV set

Tiled albedo and a unique AO atlas can't share one UV set; transferring the
albedo into the atlas (case C) would blur a room-sized floor at 512². So
textured rooms need slice 7 of the AO ticket: an optional `CpuMesh.uv1`
stream (a side stream, like `joints0`, so other pipelines' vertex layout is
unchanged) and an AO input that multiplies the albedo. One extra texture
sample per fragment. **This is a renderer scope change** and needs its own
approval and measurement (GTX 1080 and XR2).

### 4. Uniform regions cost no texels

Most of a room's wall is evenly lit: AO there is a constant. Rather than
split those regions into a separate material (more draws, and every region
boundary becomes a material seam), collapse them in the atlas:

1. Before packing, split large faces into tiles on a grid (aligned with the
   destruction `chunk_size`, so a cut chunk invalidates only its own tiles).
2. Bake at full resolution.
3. A tile whose texels are all within ε (say 1/255) of one value is repacked
   as a tiny constant patch (4 × 4 texels with gutter): all its UVs point
   into it. Tiles with real variation (corners, contacts, under the desk)
   keep their texels.
4. Repack the atlas from the survivors. Same mesh, same shader, one texture,
   one draw: the saving goes into resolution where AO actually changes.

This is what lightmappers do with flat charts; it needs no material or draw
split, and it applies to untextured case B batches as well.

### 5. Disk cache

AO slice 5 as specified: key from mesh content and settings,
`assets/data/ao_cache/<key>.mesh` (atlas UVs, remapped vertices) and
`<key>.png`; load before baking. Needed before the rooms, which are the
largest bakes yet.

## Where the code goes

`destroyable_system.rs` is 1144 lines; per AGENTS.md this does not add to
it. The view split lives in `csg_system.rs` (`batch_render_mesh` returns the
two meshes) and `destroyable_appearance.rs` (the two styles); the source-UV
and atlas remapping for intact chunks in a new `destroyable_view_uv.rs`. The
commit site in `destroyable_system.rs` changes from one view to two in
place; its split is already proposed in
[geometry-aware runtime destruction](geometry-aware-runtime-destruction.md).

## Slices

1. **Vent duct AO** (MMS only): `AmbientOcclusion.texcoord0()` on
   `subway_vent_duct` with radii for a 0.6 m duct (about 0.3 proximity,
   0.15 cavity). *Validate:* corners darken; bake time in the log.
2. **Disk cache** (AO slice 5). *Validate:* second launch loads with no
   bake; changing a setting re-bakes.
3. **Intact/cut view split** with source-continuous `uv0`. *Validate:*
   shoot a subway wall: only reached chunks change; tiling continuous across
   intact chunks; draw count +1 per damaged wall.
4. **Intact chunks keep AO** (atlas remap) and **unpack keeps AO** on
   untouched parts. *Validate:* shoot the truck bed: the cab keeps AO.
5. **`uv1` and the AO input** (own ticket first, renderer scope).
6. **Security and boiler rooms AO** on `uv1`.
7. **Uniform tile collapse.** *Validate:* atlas texels used before/after on
   the security room; no visible steps at tile borders.

## Open questions

- Should intact chunks stay a separate draw from untouched sibling boxes of
  the same unpacked batch, or rejoin a batch? (One extra draw per damaged
  primitive is the proposal; a room shot in many places adds up.)
- Cut chunks without a cut material: keep the texture (with planar cut-face
  UVs) or always use a damaged material?
- ε for the uniform collapse, and whether a tile next to a non-uniform tile
  needs a border to avoid bilinear steps.
- Android: cache-only, as in AO slice 8.

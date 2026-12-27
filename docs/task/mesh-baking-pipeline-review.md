# Mesh baking and mesh transformation pipeline review

Status: survey done 2026-12-27, design proposed. Steps 1 and 3 and the part
table of step 2 written 2026-12-27, unbuilt and unmeasured; the rest not
started.

Related: [paths and PathConstraint](path-and-path-constraint.md) (building
track along a path), the room streaming discussion (baked pieces shared and
instanced per class),
[MMS procedural renderables and parametric meshes](mms-procedural-renderables-and-parametric-meshes.md),
[mesh CSG operations](mesh-csg-operations.md),
[compute-cached mesh deformation](compute-cached-mesh-deformation.md).

## Why

Line 1 needs geometry repeated along a path at a scale (tens of thousands
of sleepers, hundreds of tunnel pieces) where building a component tree per
copy and merging it costs real load time, and full-length streaming wants
identical pieces baked once and shared. The pieces that bake and transform
meshes have grown separately and recently; before adding an array operator,
map them and give mesh operators one home.

## What exists (surveyed 2026-12-27)

Five producers, each with its own gather, merge and publish code:

| | Input | Runs | Remembers which source a triangle came from |
|---|---|---|---|
| `CombineMesh` (`combine_mesh_system.rs` `bake`) | descendant renderables | main thread, on change, found by a check every frame | no: vertices and indices are appended and the ranges dropped |
| Box shell and vertex AO (`geometry_bake.rs`, `box_shell.rs`) | MMS table of boxes | worker, on call | by surface, not by box |
| CSG for damage (`destroyable_system.rs`, `csg_system.rs` `batch_render_mesh`) | one source and its chunk grid | worker, on a hit | by chunk |
| Texture AO (`combine_mesh_occlusion.rs`, `ao_bake/`) | a combined mesh | worker | triangle order is kept, so a range table would survive it |
| Implicit surfaces (`implicit_surface_system.rs`) | fields | on change | no |

There is no extrude, bevel, mirror, array or separate operator on meshes. The
subway car's bevels are slabs placed by hand (`ceiling_bevel`, `roof_bevel`),
and `append_rounded_corner_points` only rounds the 2D star's outline.

What follows from it:

- **Separation is done by keeping the scene, not by the mesh** (as it was
  before step 3). With
  `keep_transforms` every source component stays in the world, suppressed, so
  damage can go back to it. On the first committed cut
  `DestroyableGroups::activate` unpacks every combined mesh in the damage
  owner's section, and each source becomes its own draw, hit or not.
- **The authored pieces are already the right cutting unit.** `discover` and
  `partition` cut one source box in its own frame. What's missing is taking
  that one piece out of the merged mesh.
- **The every-frame check** (as it was before step 1). Since `d23dfb81` an unchanged kept batch isn't
  walked and hashed, but its sources, materials and local transforms are still
  compared each frame, and each source suppressed again. Batches without
  `keep_transforms` never settle: each visible one has its children searched
  every frame. Adding and removing components is an event already (topology
  log). Edits to a transform aren't: moving a train writes world matrices
  through the same accessor as an edit to a part's local transform
  (`get_component_by_id_as_mut`), so a change can't be told from a ride.

## Design

### Checks become events (first, on its own)

- World-matrix writes in transform propagation go through their own accessor
  (as `World::ridden_transform_mut` does for held parts). Any other mutable
  access to a transform or renderable notes the component for combined meshes,
  as contact changes are noted.
- A pass looks only at batches holding a noted component or one the topology
  log names, batches coming out of hiding, and finished AO bakes. Batches that
  moved get their model matrix; nothing else is visited.
- Collapsed batches settle too: they have nothing left to compare.
- As built: `combine_mesh_tracking.rs` keeps each batch settled or
  dirty, and `ecs/batch_watch.rs` notes writes to watched parts and frames
  only. Batches whose parts follow an operator or layout still can't settle and
  are checked every frame they draw.

### One value between stages: a mesh with a part table

`PartMesh`: vertices, indices, and per part its source, triangle range,
surface (material, texture, colour) and bounds. Every operator takes one and
returns one, and says what became of each part (kept, changed, split, gone).
Baked boxes and imported pieces enter it alike. No GPU format change: the
table stays on the CPU.

### Fixed stages, free operators inside one of them

```
1 Gather    sources, boxes, glTF, fields      -> parts, in the root's frame
2 Shape     any list of operators, in order:
            array, mirror, extrude, bevel, boolean, separate
3 Shade     find creases, add edge loops, AO (vertex or atlas), shadow edges
4 Group     merge parts by surface, write the part table
5 Publish   draws, colliders, ray targets, ready event
```

The outer order is fixed because it is forced: AO needs the final shape and
adds edge loops, and grouping cuts across what AO refined. Only stage 2 is an
open list. Operators are plain functions behind one enum, run on the geometry
worker; no plugin registry or per-operator system. A stage's output is cached
by a key of its input's key and its full parameters, so identical cars share
one result and an edit re-runs only what is after it.

### Separate, and damage

`separate` is the inverse of grouping. It takes parts out by the table, and
should also split by connected pieces, plane or grid where the author asks.

A hit then: look up the hit part by triangle range; blank its triangles in the
merged mesh (indices rewritten to zero area, same buffer size); cut that part
alone in its own frame, as today; draw it as one extra mesh. The rest of the
batch keeps its draw, texture and AO. Damage re-enters at stage 2 for that
part only. Later, off the frame, stages 3 and 4 can fold the cut part back in
([damaged AO](damaged-ao-rebake.md)).

As built (`graphics/part_table.rs`, `CombineMeshSystem::hide_part`): the
table holds each part's source, index range and whether it is hidden; surface
and bounds wait for an operator that needs them. The first part hidden gives
the batch its own index buffer over the vertices it still shares with
identical ones (`MeshUploader::upload_mesh_indices`); each later one overwrites
its own indices there (`write_mesh_indices`), and recorded draws stay valid.
Neither waits for the GPU (`graphics/vulkano_mesh_transfers.rs`: mesh copies
run ahead of the next frame, skinned meshes excepted). The live timings'
`mesh_uploads` is the CPU time all mesh uploads take. A later edit to the batch
bakes it without the cut parts, AO included. The hit part comes from its
source, which damage already knows, not from a triangle.

Once damage reads the table, a batch needn't keep its source draw components
alive; colliders stay as they are. That is a separate step: raycasts against
merged parts use the sources today.

### Bevel and extrude

Start with `extrude(profile, length, { chamfer })`: a 2D outline swept
straight, edges chamfered. It covers the car's roof and ceiling edges, trims,
ledges and stairs. A bevel of any mesh's edges needs adjacency, corner cases
at vertices and closed input; leave it until something needs it.

### Array along a path

`CombineMesh.along(path, every)`: build the children once, write copies of
their vertices at each path frame (or keep one mesh and draw it instanced), no
script per copy. A stage 2 operator, and the one Line 1 track asked for.

## Order of work

1. Events instead of checks in `combine_mesh_system.rs`. No visual change.
2. `PartMesh` and the table out of `CombineMesh`'s bake; one shared merge
   function for it and `batch_render_mesh`. Table done; the bake is still in
   `combine_mesh_system.rs` and the merge isn't shared, because the two treat
   normals differently (`bake` applies the model matrix, `Batch::push` its
   inverse transpose), so sharing changes the shading of unevenly scaled
   curved parts and wants a look on screen.
3. `separate` by part, and damage using it instead of unpacking the section.
   Done for damage; no `separate` for scripts yet.
4. Extrude with chamfer; array along a path.
5. Box shells and vertex AO as stages over `PartMesh`
   ([phases](geometry-bake-phases-and-vertex-ao.md)).

Each lands and is measured alone. `combine_mesh_system.rs` is about 800 lines
without its tests: the bake moves out in step 2, into `graphics/` beside the
other mesh code.

## Open questions

- MMS form for stage 2: child components of `CombineMesh` in order, or methods
  (`CombineMesh.mirror("x")`)?
- Whether a hit part blanks its triangles in place (one small index upload) or
  the merged mesh is re-uploaded without it. Shared batches need a copy of
  their own first either way.

## Validation

- Load time of Line 1's track built by MMS loops versus the array operator.
- Identical tunnel pieces share one mesh (upload count in the draw census).
- Step 1: `prep_combined_meshes` (1.6 ms at Union, 2026-12-27) with nothing
  changing; tests that an edited local transform, material, UV or AO setting
  still rebuilds, and that a moved parent doesn't.
- Step 3: draws and frame time on the first hit on a train car, and that the
  car's other pieces keep their texture and AO.

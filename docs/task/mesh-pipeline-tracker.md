# Mesh pipeline tracker

What is done and what is next. The reasons and the survey are in the
[pipeline review](mesh-baking-pipeline-review.md).

`[x]` written, `[ ]` not started. Everything written so far shipped without a
build here; "checked" says what has been seen on the GTX 1080 + Focus 3.

## The idea: one mesh, and a table of its parts

Merging copies the vertices and triangles of many small meshes into one flat
vertex list and one flat index list. Each source's triangles end up as one
unbroken run of the index list. The table has a row per run:

| part | came from (component) | indices | hidden |
|---|---|---|---|
| 0 | wall panel | 0..36 | no |
| 1 | door frame | 36..108 | no |
| 2 | bench | 108..144 | yes (cut by damage) |

- The GPU gets only the flat mesh and draws it in one go. The table stays on
  the CPU.
- A row points at the **component** a part came from, not at another mesh. The
  component leads to the original mesh, its transform and its material.
- The original meshes aren't changed or used up. Many parts can come from the
  same one (every box is the same cube).
- A merged mesh holds one material, so one object can be several merged
  meshes, each with its own table.

`ComposedMesh` (not written) is the flat mesh and its table held as one value.
It is what every mesh operator takes and returns; a plain mesh is one with a
single part. (`CombineMesh` is the component that merges its children.)
Today they travel separately, so an operator that changed the mesh would leave
the table wrong. With one value every operator takes a `ComposedMesh` and returns
a `ComposedMesh`, and operators can be chained:

    gather -> array -> extrude -> AO -> merge -> GPU

One thing to settle when writing it: identical batches share one mesh, but
their components differ. So rows in a shared result should be numbered parts,
and each batch keeps its own list from part number to component.

## Done

- [x] Combined meshes are looked at when something touches them, not every
  frame (`1cc93e93`). Checked: runs. `prep_combined_meshes` not re-measured
  (1.6 ms before).
- [x] Part table; a cut hides only its own part (`ddeb6ab5`). Checked: Union
  slows down less when trains are damaged (by eye, no recording).
- [x] Part of a mesh can be updated on the GPU, without waiting for it
  (`da91e938`). Checked: runs.
- [ ] Results of the tests for these three: `part_table`, `combine_mesh`,
  `destroyable`, `subway`, and
  `a_mesh_is_overwritten -- --ignored`.

## 1. ComposedMesh and one merge

- [ ] `ComposedMesh` in `graphics/part_table.rs`: `CpuMesh` + table, numbered
  parts.
- [ ] Move the merge out of `combine_mesh_system.rs` (`bake`) into `graphics/`,
  taking plain meshes, matrices and UVs, so it doesn't need the `World`.
- [ ] Use it for cut pieces too (`Batch::push` in `csg_system.rs`). The two
  treat normals differently: `bake` uses the model matrix, `Batch::push` its
  inverse transpose, which is the correct one under uneven scale. Boxes look
  the same either way; stretched curved parts will be shaded differently.
- [ ] AO bake takes and returns a `ComposedMesh`.

Check: same vertex, index and draw counts as before; look at stretched curved
parts; no slower to bake.

## 2. Extrude with a chamfer

- [ ] `extrude(profile, length, { chamfer })`: a 2D outline swept straight.
- [ ] Decide how scripts write operators: child components of `CombineMesh`
  in order, or methods.
- [ ] Use it for the subway car's roof and ceiling edges, which are slabs
  placed by hand (`roof_bevel`, `ceiling_bevel`).

Check: the car looks right inside and out, and those edges still take damage.

## 3. Array along a path

- [ ] Repeat a `ComposedMesh` at each step along a path, no script per copy
  ([paths](path-and-path-constraint.md)).
- [ ] Use it for Line 1's track and tunnels.

Check: load time against the script loop.

## 4. Later, when something needs it

- [ ] `separate` for scripts: by part, by connected piece, by plane.
- [ ] Mirror (must also flip the triangles' winding).
- [ ] Box shells, vertex AO and edge lines as steps over `ComposedMesh`
  ([phases](geometry-bake-phases-and-vertex-ao.md)).
- [ ] Fold cut parts back in, with fresh AO
  ([damaged AO](damaged-ao-rebake.md)).
- [ ] Bevel the edges of any mesh. Much harder than a chamfered extrude.

## File sizes

- `combine_mesh_system.rs`: about 780 lines without tests. Section 1 takes the
  merge out.
- `destroyable_system.rs`: 1,261 lines with its tests. Needs its own split
  ticket before more is added.

## Not part of this

Frame rate at Union. The next lever there is
[frame overlap](frame-overlap-and-physics-step-rate.md), not this pipeline.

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

`ComposedMesh` (`graphics/composed_mesh.rs`) is the flat mesh and its parts'
ranges held as one value. It is what every mesh operator takes and returns; a
plain mesh is one with a single part. (`CombineMesh` is the component that
merges its children.) An operator that changes triangles updates the ranges
with them, so operators can be chained:

    gather -> compose -> array, cut, bevel -> vertex AO -> split by material -> GPU

Its parts are numbers, not components, so identical objects can share the
result. Each `CombineMesh` batch keeps its own `PartTable` from those numbers
to its components, and which of them are hidden.

Parts don't carry a material yet: a batch still has one. That comes with the
first operator that needs to see several, which is vertex AO.

## AO goes in the vertices

Vertex AO is the default (decided 2026-12-27): texture AO costs memory
bandwidth for every pixel drawn. Texture AO stays for high-poly models, where
splitting triangles would cost more than the texture.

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

- [x] `ComposedMesh`: vertices, indices, numbered parts. The merge moved into
  it out of `combine_mesh_system.rs`, and doesn't need the `World`.
- [x] Cut pieces use the same merge (`batch_render_mesh` in `csg_system.rs`).
  Normals follow the inverse transpose for both now. Boxes look the same;
  curved or sloped parts stretched unevenly are shaded differently.
- [ ] Tests on the user's machine: `composed_mesh`, `part_table`,
  `combine_mesh`, `csg`, `destroyable`, `subway`.
- [ ] Look: stretched curved parts in combined meshes, and cut pieces.

Desktop shaders (`toon-mesh.vert` and others) still turn normals by the plain
model matrix, so the same stretched curve drawn uncombined is shaded the old
way. Android's use the inverse transpose. Not changed here.

## 1b. Vertex AO on a ComposedMesh

- [x] `bake_vertices` (`ao_bake/vertices.rs`): takes a `ComposedMesh`, splits
  edges where a straight blend between vertices misses the real occlusion,
  and gives back the same parts with new ranges. Same two terms as the texture
  bake. At most 4 times the triangles (plus 256).
- [x] Stored as the length of the vertex normal, which shaders normalise away
  anyway: no texture, no second UV set, no larger vertex. `toon-mesh.vert` and
  Android's `surface.vert` multiply it into the vertex colour, so every
  fragment shader paired with them shows it unchanged. Meshes without AO have
  unit normals and read as fully open.
- [x] `AmbientOcclusion.vertices()`, now the default; `texcoord0()` is still
  the texture.
- [x] The pickup's body uses it, with the same radii and strength as before.
- [ ] Look at the pickup beside the old one, and compare its bake line in the
  log (triangles before and after, ms) and GPU time. `debug_proximity()` and
  `debug_cavity()` still work.
- [ ] An albedo texture on the pickup's body.
- [ ] `mountain_sunrise.mms` and the interceptor examples.
- [ ] Contact shadows between parts that only touch. As in the texture bake, a
  wall standing on a floor darkens it only if they share an edge: a pole in the
  middle of a floor doesn't yet. Box shells do find these contacts
  (`box_shell.rs`), and still keep AO in `uv.x`.
- [ ] Parts carry their material, so one bake sees a whole object of several
  materials and is split by material afterwards. Today AO sees one
  `CombineMesh`, which has one.
- [ ] `vertex-lambert-mesh.vert` shades each triangle flat, so it ignores
  vertex AO.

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
- [ ] Box shells and edge lines as steps over `ComposedMesh`
  ([phases](geometry-bake-phases-and-vertex-ao.md)).
- [ ] Fold cut parts back in, with fresh AO
  ([damaged AO](damaged-ao-rebake.md)).
- [ ] Bevel the edges of any mesh. Much harder than a chamfered extrude.

## File sizes

- `combine_mesh_system.rs`: about 780 lines without tests. Little left in it is
  mesh work now: `bake` finds the sources' meshes and hands them over.
- `destroyable_system.rs`: 1,261 lines with its tests. Needs its own split
  ticket before more is added.

## Not part of this

Frame rate at Union. The next lever there is
[frame overlap](frame-overlap-and-physics-step-rate.md), not this pipeline.

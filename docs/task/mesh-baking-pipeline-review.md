# Mesh baking and mesh transformation pipeline review

Status: open, 2026-12-23. Survey and proposal; nothing changed yet.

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

## What exists (to survey)

- `CombineMesh` (`system/combine_mesh_system.rs`, `combine_mesh_occlusion.rs`):
  merges a subtree's renderables into one mesh; `keep_transforms` keeps the
  sources (needed for raycasting merged parts).
- `system/geometry_bake.rs`: baked geometry and surface bindings.
- Procedural meshes in `graphics/mesh.rs` and friends: cylinder, helix tube,
  torus (`mesh_torus.rs`), lathe (`mesh_lathe.rs`), grid (`mesh_grid.rs`),
  annulus, polygon (`RenderAssets::polygon_mesh`, keyed by name: the first
  key wins).
- CSG (`system/csg_system.rs`, `graphics/csg_mesh*.rs`) and implicit
  surfaces (`system/implicit_surface_system.rs`, `graphics/implicit_mesh.rs`).
- Destroyable carving and fragments.
- AO baking (`graphics/ao_bake`).

Questions for the survey: where each takes its input (components, CPU
meshes, assets), when it runs (load, on change, per frame), what it caches
and by what key, and how results reach the renderer and the collision and
raycast indexes.

## Proposal

- One place for mesh operators, applied at bake time to a subtree's merged
  CPU mesh: array (along an axis, along a path), mirror, extrude, bevel,
  CSG. `CombineMesh` is the natural host: "bake my children, then apply
  these operators".
- First operator: array along a path, `CombineMesh.along(path, every)`:
  build the children once, write copies of their vertices at each path
  frame (or keep one mesh and draw it instanced), no script per copy.
- Cache baked results by a content key (the operators and their inputs),
  comparing full parameters, not a name, so identical pieces share one
  upload (fixes the polygon cache's first-key-wins trap for new code).

## Validation

- Load time of Line 1's track built by MMS loops versus the array operator.
- Identical tunnel pieces share one mesh (upload count in the draw census).

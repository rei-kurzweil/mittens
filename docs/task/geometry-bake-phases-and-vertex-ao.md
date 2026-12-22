# Geometry bake phases and a vertex AO system

Date: 2026-12-21

Status: notes for discussion. Nothing here is implemented; agree on the
shape (especially the authoring form and the phase order) before starting.
Related: [AO baking](ambient-occlusion-baking.md) (texture AO),
[CSG first slice](csg-system-first-slice.md),
[damaged surfaces keep texture and AO](damaged-surfaces-keep-texture-and-ao.md).

## What exists today

The tile plinths, the Radio Tower station shell and the subway platform are
**not** built in MMS. MMS only lists a few boxes and names their surfaces;
everything else runs in Rust on a worker thread
(`src/engine/ecs/system/geometry_bake.rs`, `src/engine/graphics/box_shell.rs`):

| Step | Where | What it does |
|---|---|---|
| Describe | MMS: `Geometry.box_shell(root, { boxes, openings?, surfaces })` | Axis-aligned boxes (max 256), a surface tag per face (-X,+X,-Y,+Y,-Z,+Z), optional back faces and openings; per surface a material, texture, colour, `uv_x`, `collision`. |
| Resolve the composite | worker: `BoxShell::build` | For each box face, clips away the parts covered by other boxes (hidden faces between touching or overlapping boxes) and by openings, and records **contacts**: the footprints of the boxes that cross that face, with their height. |
| Mesh | worker: `BoxShell::meshes(None)` | One quad per remaining panel, grouped into **one mesh per surface** (that's the "faces built one by one and merged by material" step). |
| Publish | main thread: `GeometryBakes::publish` | One renderable per surface under the owner, the material shared, and static collision panels (a thin box per panel); then the `BoxShellReady` event. |
| Vertex AO | MMS calls `Geometry.bake_vertex_ao(root, { width })` on `BoxShellReady`; worker: `BoxShell::meshes(Some(width))` | Re-meshes from the same resolved shell: every panel is cut again round each contact (edge loops at the contact edge and at `width/2` and `width` out) and each vertex's occlusion goes into `uv.x`. The new meshes replace the old ones (`VertexAoReady`). |

Shaders that read `uv.x` as AO: `pool-tiles.frag` and `cartoon-grass.frag`
(`vertex_ao` input). `anime-triplanar.frag` doesn't, which is why the
subway platform (floor tiles, concrete) has no vertex AO yet: the bake
refuses a shell with any exposed surface lacking `uv_x`.

Separately, there is texture-space AO (`ao_bake/`, `AmbientOcclusionComponent`
under `CombineMesh`, for arbitrary meshes such as the pickup) and the CSG
worker (`csg_system.rs`, for authored `CSG { Subtraction }` and destroyable
chunks), which works on triangle `Solid`s.

## What feels off

1. **Two calls and an event for one result.** Every user writes the same
   `on(root, "DataEvent", ...)` hook to ask for AO once the shell exists, and
   the shell draws once without AO, then swaps.
2. **AO is tied to box contacts.** Occlusion only comes from a box crossing
   another box's face. Rotated boxes, the tunnel bend's ring sectors, a
   lathe or CSG output can't take part.
3. **CSG and AO don't know about each other.** Cutting a box-shell wall
   (destruction) produces triangles with no contacts. The AO in `uv.x`
   would be interpolated across the cut, and nothing re-derives it.
4. **AO needs every exposed surface to opt in** (`uv_x`), so one surface on
   a shader without AO (concrete, floor tiles) turns it off for the whole
   shell.

## The phase order

Your intuition is right: AO has to see the final composite shape, and it
adds edge loops, so it comes after the shape is resolved and before
anything that only groups or uploads:

```
1. Describe       volumes + surface tags (MMS)
2. Compose        hidden-face removal, openings, CSG booleans   -> one solid
3. Find creases   concave edges / contacts of the composed shape
4. Refine         insert edge loops round the creases (AO width)
5. Shade          per-vertex occlusion into uv.x (or a texture for arbitrary meshes)
6. Group          merge triangles by surface (material + texture + colour)
7. Publish        renderables, colliders, events
```

Today steps 2 and 3 are one step (`build` finds contacts while clipping),
4 and 5 are one step, and 6 happens inside meshing. Grouping must come
after refinement, because the refinement cuts across surface boundaries
(a grass top's AO comes from the tile wall that rises above it).

CSG goes in step 2: a boolean changes the shape, so creases (and AO) must be
found after it. Re-running 3–7 after a destruction cut is how damaged walls
would get correct AO back (see `damaged-ao-rebake.md`).

## A possible system

Not a decision, a sketch to argue with.

- **Authoring as components, not calls:**

  ```mms
  T {
      BoxShell { boxes = ... surfaces = ... }   // or Geometry.box_shell as now
      VertexAO.width(1.1).strength(0.55)        // optional child
  }
  ```

  One job runs every phase. If you want the fast first draw, the system
  publishes once after step 6 without AO and again after step 5. That's the
  system's choice, not every script's.
- **One worker, one job type, phases as functions** over a shared
  intermediate (a welded polygon soup with surface tags and adjacency), so
  box shells, sectors and CSG results all enter at step 2 and leave at 7.
- **Creases from the mesh, not from boxes.** For axis-aligned boxes the
  current contacts are exact and cheap, so keep them as a fast path. For
  anything else, find concave edges from face adjacency (dihedral angle) and
  measure distance to them in the face plane. That's what `occlusion()`
  already does for contact rectangles.
- **Per-surface opt-in instead of all-or-nothing:** a surface without `uv_x`
  simply isn't refined or shaded; it still casts occlusion onto those that
  are.

## Questions to settle first

1. Component (`VertexAO {}` under the shell) or keep `Geometry.*` calls but
   make AO an option of `box_shell` (`ao = { width }`)?
2. Should the triplanar shaders (`anime-triplanar.frag`) read `uv.x` AO too,
   so concrete and floor tiles can take part? (A one-line multiply, like
   `pool-tiles.frag`.)
3. Which shapes go beyond boxes first: rotated boxes, ring sectors (the
   tunnel bend), or CSG output?
4. After a destruction cut: re-run AO for the whole shell, or only for the
   chunks that changed?
5. Cache bakes on disk (as the texture-AO ticket plans), or are they fast
   enough to stay runtime-only? Box shells today are small: 16 boxes become
   a few hundred panels.

## Performance constraints

- All phases stay on the worker. The render loop only swaps meshes.
- Panel or triangle budget per job (today 50 000 panels) and a bounded queue
  (8 jobs).
- One mesh per surface per shell, so the draw count doesn't grow with
  refinement.
- No per-frame cost: AO is baked into vertices.

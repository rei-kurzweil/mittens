# Wave grid material base

Date: 2026-12-03

Status: implemented, unbuilt and untested on device.

`MaterialBase.wave_grid()` gives a custom material an engine-owned vertex
stage (`assets/shaders/wave-grid-mesh.vert`) that lifts each vertex along
world +Y by three directional swells, so a tessellated grid heaves like the
sea. It has toon-mesh.vert's interface; only the displacement differs.

The swells are read from the material's own uniform block (set 1,
binding 0, now visible to the vertex stage as well as the fragment), which
must begin with:

```glsl
float time_seconds; float big_height; float big_length;
```

They are the same three swells (directions, lengths, deep-water speeds) as
`ocean.frag`'s big waves, so its analytic normals match the moved surface.
Ripples stay in the fragment's shading only.

Pair it with `R.grid(cells_x, cells_z)`: a unit plane in XZ facing +Y,
split into cells (shared per cell count). The Subway Station's sea
(`subway_back_line.mms`, `ocean_material()` in
`assets/components/materials/ocean.mms`) is a 160 x 160-cell grid over
400 m round the coast and a coarse grid to the horizon 0.6 m under it.

Static meshes only (`never_deforms`): no cached-deformation variant.
The Android renderer refuses it, as every base but the plain surface,
with an explicit error.

Validation: the ocean shader's compile test; on device, the swells move
the surface near the coast, the glint and normals follow the swells, the
near grid's edge doesn't show against the far one, frame time on the Focus 3
with the sea in view.

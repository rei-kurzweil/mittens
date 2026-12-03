# Procedural Renderables

Date: 2026-06-30

Related how-to:

- [docs/how_to/procedural_renderables_in_mms.md](../how_to/procedural_renderables_in_mms.md)

## Goal

Document the engine-facing procedural `Renderable` surface:

- which built-in procedural renderables exist
- what their Rust/API constructors are
- what parameters they take
- how they are expected to round-trip through MMS authoring

This doc is API/spec oriented. For authored `.mms` examples, see:

- [docs/how_to/procedural_renderables_in_mms.md](../how_to/procedural_renderables_in_mms.md)

## Current procedural renderables

These renderables are generated procedurally by engine code and registered into
`RenderAssets` at spawn time.

Currently implemented:

- `icosahedron`
- `partial_annulus_2d`
- `star`
- `heart`
- `polygon`
- `lathe`
- `grid`

## Rust component constructors

The current Rust-facing constructors live on:

- [src/engine/ecs/component/renderable.rs](../../src/engine/ecs/component/renderable.rs)

### `RenderableComponent::icosahedron(...)`

```rust
RenderableComponent::icosahedron(render_assets, tessellations, sphericalness)
```

Parameter meanings:

- `tessellations: u32`
- `sphericalness: f32`

Geometry contract:

- starts from an icosahedron centered at the origin
- recursive face tessellation subdivides each triangle into 4
- `sphericalness=0.0` keeps subdivided vertices on the original face planes
- `sphericalness=1.0` projects them onto the circumscribed sphere
- intermediate values blend linearly between those two positions

Implementation:

- [MeshFactory::icosahedron](../../src/engine/graphics/mesh.rs)

### `RenderableComponent::partial_annulus_2d(...)`

```rust
RenderableComponent::partial_annulus_2d(
    render_assets,
    inner_radius,
    outer_radius,
    start_angle_radians,
    sweep_angle_radians,
    segments,
)
```

Parameter meanings:

- `inner_radius: f32`
- `outer_radius: f32`
- `start_angle_radians: f32`
- `sweep_angle_radians: f32`
- `segments: u32`

Geometry contract:

- 2D annulus arc in the XY plane
- front face normal is `+Z`
- if sweep is effectively `2π`, it falls back to the full annulus generator
- negative sweep is normalized to an equivalent positive arc

Implementation:

- [MeshFactory::partial_annulus_2d](../../src/engine/graphics/mesh.rs:598)

### `RenderableComponent::star(...)`

```rust
RenderableComponent::star(
    render_assets,
    points,
    inner_radius_fraction,
    outer_bevel_segments,
    inner_bevel_segments,
)
```

Parameter meanings:

- `points: u32`
- `inner_radius_fraction: f32`
- `outer_bevel_segments: u32`
- `inner_bevel_segments: u32`

Geometry contract:

- 2D filled star in the XY plane
- front face normal is `+Z`
- `points` is clamped to at least `3`
- `inner_radius_fraction` is clamped into a safe range
- `0` bevel segments means a sharp corner at that corner family

Implementation:

- [MeshFactory::star](../../src/engine/graphics/mesh.rs:667)

### `RenderableComponent::heart(...)`

```rust
RenderableComponent::heart(render_assets, segments)
```

Parameter meanings:

- `segments: u32`

Geometry contract:

- 2D filled heart in the XY plane
- front face normal is `+Z`
- silhouette is sampled from a standard heart curve
- `segments` is clamped to a practical minimum for stability

Implementation:

- [MeshFactory::heart](../../src/engine/graphics/mesh.rs:710)

### `RenderableComponent::polygon(...)`

```rust
RenderableComponent::polygon(render_assets, mesh_key, points)
```

Future typed MMS signature:

```mms
polygon(mesh_key: str, points: [[f32; 2]]): Renderable
```

This is a filled, simple 2D polygon without holes, strokes, or bevels. It is
triangulated by ear clipping, accepts either boundary winding, emits XY-plane
positions, `+Z` normals, and bounding-box UVs, and rejects malformed or
self-intersecting boundaries. `mesh_key` is a global identity within one
`RenderAssets`. The first registration defines that key's canonical geometry;
later uses immediately share its CPU handle without rechecking points. Different
geometry therefore requires a new namespaced, versioned key.

### `RenderableComponent::lathe(...)`

```rust
RenderableComponent::lathe(render_assets, profile, segments)
```

```mms
R.lathe(profile: [[f32; 2]], segments: u32 = 32): Renderable
```

A surface of revolution: `profile` is a polyline of `[radius, height]`
points (radius >= 0) spun a full turn about +Y in `segments` steps
([MeshFactory::lathe](../../src/engine/graphics/mesh_lathe.rs)). The surface
faces the profile's right as it is walked, so a profile that climbs an outer
wall faces out and one that descends the inside of a bowl faces in; one
profile can run up the outside, over a rim and down into a bowl as a single
surface with nothing hidden inside it. Normals are smooth along the profile;
a repeated point makes a crease. A point at radius 0 closes the surface.
U runs once round, V along the profile's length. Meshes are shared per
profile and segment count in `RenderAssets`. Used by the toilet, the vessel
sink and `sink_counter` (whose countertop holes are `polygon` quarters on the
same ring vertices as the basin's rim).

## MMS-facing constructor names

These Rust constructors are exposed to MMS as:

- `R.icosahedron(...)`
- `R.partial_annulus_2d(...)`
- `R.star(...)`
- `R.heart(...)`
- `R.polygon(mesh_key, points)`
- `R.lathe(profile, segments)`
- `R.grid(cells_x, cells_z)` (a unit plane in XZ facing +Y, cells_x by cells_z quads, for surfaces a vertex stage moves: `MaterialBase.wave_grid()`)

The MMS materialization path lives in:

- [src/meow_meow/component_registry.rs](../../src/meow_meow/component_registry.rs:1072)

## Round-trip / authored provenance

Procedural renderables store authored shape metadata on:

- `AuthoredRenderableShape`

in:

- [src/engine/ecs/component/renderable.rs](../../src/engine/ecs/component/renderable.rs:10)

That metadata is used so saving / re-emitting MMS can preserve:

- constructor name
- constructor arguments

Current emitted MMS forms:

- `Renderable.icosahedron(...)`
- `Renderable.partial_annulus_2d(...)`
- `Renderable.star(...)`
- `Renderable.heart(...)`
- `Renderable.polygon(mesh_key, points)`

## Example files

MMS example:

- [examples/pride.mms](../../examples/pride.mms)

Runtime wrapper:

- [examples/pride.rs](../../examples/pride.rs)

For a usage-oriented walkthrough with labeled parameter examples, see:

- [docs/how_to/procedural_renderables_in_mms.md](../how_to/procedural_renderables_in_mms.md)

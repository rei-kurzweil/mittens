# Tube (line) lights

Date: 2026-12-21

Status (2026-12-22, unbuilt): `TubeLightComponent` (MMS `TubeLight`, `TL`)
is in, light type 4 packs its half segment into `direction_angle.xyz`, and
the shared light include lights it from the nearest point on its segment.
On the include so far: `anime-triplanar.frag`, `anime-surface.frag`,
`pool-tiles.frag` (the TTC station's floor, concrete, walls, tactile strip,
rails and fixture joints). The TTC Line 1 station
(`examples/ttc_line_1.mms`) lights each platform row with one tube light
(`assets/components/platform_tube_light.mms`). Remaining shaders move onto
the include one at a time; until then they light a tube as a point at its
middle.

## Today

- Light types: 1 point, 2 directional, 3 spot (`VisualLight.light_type`,
  `src/engine/graphics/light_data.rs`). The packer maps anything else to
  point.
- One shared buffer of at most 64 lights (`MAX_LIGHTS`). Every lit pixel
  loops over all of them. Android errors past 64
  (`android/src/renderer/materials.rs`).
- There's **no shared GLSL include**. Each lit shader declares `Light` and
  runs its own loop, so a new light type means editing each one.

## How lights reach materials (custom and built-in alike)

- Lights are a storage buffer (SSBO), not a UBO: `set=0, binding=1` in the
  global set (`pipeline_descriptor_set_layouts.rs`). Every pipeline uses
  that one global layout whatever its `MaterialBase`, and the same buffer
  is bound for all of them.
- `MaterialBase` picks the engine's vertex stage, the pass, blending and
  deformation, not which lights a material can see. Set 1 is the
  material's own block, texture and cube input. Set 2 holds per-instance
  data and the deformation cache.
- A custom material's fragment shader declares the light block itself, and
  `custom_material.rs` (`validate_engine_block`) checks it by SPIR-V
  reflection: readonly, a u32 header, exactly 64 lights at a 64-byte stride,
  four `vec4`/`uvec4` members. So the **ABI has room for a new type without
  any layout change**: `meta.x` is the type, `meta.y` the spot's inner cone,
  and `meta.z` and `meta.w` are unused. A tube's half segment can go in
  `direction_angle.xyz` (unused by points) and its radius in `meta.z`
  (float bits).
- Android compiles the same `assets/shaders/*.frag` for custom materials
  (its own vertex stages are in `android/shaders/`), so a shader edit covers
  both.
- **Which lights are uploaded:** the first 64 lights that aren't hidden, in
  the order they were added (`VisualWorld::drawn_lights`). Nothing picks the
  nearest ones yet, so a big map can push nearby lights out.

### Materials that only respond to some types

- `sunrise-mountain.frag`: directional only.
- `cloud-splat.frag`: directional and point only. It ignores spots, and
  would ignore a tube.
- `vertex-lambert-mesh.vert` (`MaterialBase.vertex_lambert()`, the old
  subway tunnels): lights per vertex, so a tube's falloff is only as fine
  as the mesh.
- Everything else treats any type that isn't directional as a point light,
  with a cone for spots. An un-updated shader would light a tube as a
  point at its middle.

## What a tube light needs

A segment from A to B with a radius, colour, intensity and range. For
diffuse shading, the usual cheap form is the **representative point**:
light the pixel from the point on the segment closest to it (Karis 2013,
"Real Shading in UE4"), then attenuate as a point light. It costs a few
more instructions than a point light, has no extra texture reads, and gives
an even wash along the whole tube instead of hot spots.

```glsl
// kind 4: tube. direction_angle.xyz = half the segment (B - A) / 2
// (spots use it for their axis; tubes don't need a cone).
vec3 p = light.pos_intensity.xyz;              // segment middle
vec3 h = light.direction_angle.xyz;            // half segment
float t = clamp(dot(v_world_pos - p, h) / max(dot(h, h), 1e-6), -1.0, 1.0);
vec3 delta = p + h * t - v_world_pos;           // then exactly as a point light
```

Specular (pool tiles, plastic) would also need the reflection-ray form to
draw a streak instead of a dot. Diffuse alone looks right for the anime
shaders.

## Engine side

- `TubeLightComponent` (MMS `TL.color(...).intensity(...).distance(...).length(l)`),
  running along its local Z.
- `VisualLight`: light_type 4, half segment in `direction_ws` (scaled by
  length / 2). `LightsSSBO::from_lights` keeps type 4 instead of mapping it
  to 1.
- Range culling (once lights are chosen by distance rather than taken as
  the first 64) measures distance to the segment.

## Shaders to update (the loop in each)

The ones that read the light buffer:

`anime-surface.frag`, `anime-mesh.frag`, `anime-cutout.frag`,
`anime-directional-fill.frag`, `anime-triplanar.frag`, `toon-mesh.frag`,
`lambert-toon.frag`, `vertex-lambert-mesh.vert`, `plastic.frag`,
`pickup-painted-metal.frag`, `pool-tiles.frag`, `pool-water.frag`,
`pool-water-cube.frag`, `cartoon-grass.frag`, `cartoon-grass-dome.frag`,
`sunrise-mountain.frag`, `cloud-splat.frag`, plus the Android renderer's
copies.

A shader that isn't updated would treat type 4 as a point light at the
tube's middle (except `cloud-splat.frag`, which would skip it), which
still looks fine from a distance. So the change can be
rolled out shader by shader, starting with the subway's: anime-triplanar
(concrete, floor tiles), pool-tiles (walls, tactile strip), anime-surface,
and vertex-lambert (the old subway tunnels).

### The shared light include (done 2026-12-22, unbuilt)

`assets/shaders/include/mesh_surface_lights.glsl` holds the `LIGHT_TYPE_*`
constants, `Light`, the buffer (`g_lights`), `light_count()`,
`light_direction()` (direction and distance to a light; **the tube's
closest point goes here**), `light_range_fade()`, `light_cone()` and
`light_attenuation()` (the anime family's falloff). A shader opts in with:

```glsl
#extension GL_GOOGLE_include_directive : require
#include <mesh_surface_lights.glsl>
```

`#include <name>` reads `assets/shaders/include/`; `#include "path"` reads
beside the including file. All three compile paths resolve it:

- runtime custom materials (desktop and Android):
  `src/engine/graphics/shader_includes.rs`, used by
  `custom_material::compile_source`;
- the desktop built-ins: `include: ["assets/shaders/include"]` on the
  `vulkano_shaders::shader!` macros of `toon-mesh.frag`, `anime-mesh.frag`
  and `vertex-lambert-mesh.vert`. Add it to any other macro shader that
  starts including;
- `android/build.rs`: its own include callback, set on each options clone
  (shaderc's clone drops it).

Moved so far: `anime-triplanar.frag`. Its SPIR-V has the same bindings and
block layout as before (checked with glslc + spirv-dis). The others move
one at a time. Each one keeps its own falloff where it differs (pool tiles'
linear specular fade uses `light_range_fade`).

**Android bundles:** `android/src/demo_assets.rs` lists every file a demo
scene ships. A bundled shader that starts including (`pool-tiles.frag` and
`anime-surface.frag` are bundled) needs
`assets/shaders/include/mesh_surface_lights.glsl` added to the same bundle.

## Why it's worth it

A row of 24 lamps is one light instead of three or more points. A
150 m station today spends 18 of the 64 slots on its two platforms; with
tubes, 6. Every pixel also loops over fewer lights.

## The look (already built in `platform_tube_light.mms`)

- The lamps are full `R.cylinder`s with their axis in the ceiling plane, so
  only the lower half shows. There's no half-cylinder primitive (see below).
- Metal joints between lamps are slightly fatter cylinders, batched
  separately (emissive lamps in one `CombineMesh`, metal in another).
- One gaussian glow line per lamp and a wide faint haze per row (kept under full
  brightness where they add up, so the dark spacers show between lamps), all one
  instanced draw.

### Half cylinders

There's no `R.` built-in for a partial cylinder. Closest:
`R.helix(inner, outer, 0, start, sweep, segments, wall_height)` gives a flat
annular sector with walls up its inner and outer edges (the tunnel bend
uses it), so its inner wall alone is a partial cylinder, but it comes with
the ring and outer wall. `R.partial_torus` sweeps a full round tube. A
`R.partial_cylinder(radius, height, start, sweep, sides)` would be a small
addition next to `cylinder` in `renderable_registry.rs` if a fixture needs
the back half open (one that isn't pressed into a ceiling).

## Flicker on surfaces facing along a tube (fixed 2026-12-22)

With the plain nearest point, a surface facing along the tube (within its
length) is lit from a point in its own plane: N.L is float noise around 0
and the anime shaders' `dot(N, L) > 0` facing test flickers from frame to
frame. `light_direction(light, pos, N, ...)` (the include's overload that
takes the surface normal) lights it from the nearest point on the part of
the segment at least `TUBE_FRONT` (2 cm) in front of the surface; a surface
entirely behind the tube keeps the plain nearest point and stays unlit.
anime-surface, anime-triplanar and pool-tiles use it; new shaders on the
include should too.

## Specular streaks (2026-12-22)

Shiny surfaces (the station's pool-tile walls) still took a tube's
highlight from its single nearest point, a spot that slid along the wall
as you moved: it read as a point light. `light_specular_direction(light,
pos, R, L)` returns the direction to the point on the tube nearest the
reflected view ray `R` (Karis 2013), so the highlight is a streak along the
tube; pool-tiles.frag uses it for its Blinn half vector.

## Lamp strings (2026-12-22, unbuilt)

`TubeLight....frequency(lamps_per_metre).phase(cycles)` turns a tube into
a row of point lights that costs one light. `light_position` in the include
snaps the nearest point on the segment to the nearest lamp: lamps sit where
metres from the segment's start × frequency + phase is a whole number, kept
inside the segment. Every shader on the include lights from that lamp as a
point, with its normal falloff and direction, and with no extra call.
`light_specular_direction` uses the lamp too, not a streak. A plain tube
pays one more float compare (frequency > 0). The data travels in
`meta.zw` (float bits), so the buffer layout is unchanged.

It's exact while the light's `distance` is at most half the spacing: no
surface is in reach of two lamps. With a longer reach, a surface where two
lamps overlap takes only the nearer one. That leaves a faint step at the
midpoint. The tunnels (ttc/tunnel_light.mms) use 6 m with 8 m spacing so
the floor under each lamp is lit, and accept the step. If it shows,
evaluate the two nearest lamps (an unrolled pair, no loop).

Shaders with their own light loops (plastic, the anime-mesh and toon-mesh
families, cartoon grass) light it as a point at its middle, as they do any
tube.

## Later: one tube light for many small lights

An idea, not planned yet. Several entities may each want a small point light of
their own (the red `ship_light`s in the garage's trench, lamps along a hall).
Where they're evenly spaced in a line and share a colour and reach, one
`TubeLight` with a `frequency` lights the same surfaces for the cost of one
light. Today the scene decides that by hand (`ship_light`'s `light = false`
with `flash_light`). The engine could find such rows itself and register one
light for them.

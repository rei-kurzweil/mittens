# Reflection quality settings

One graphics setting for how reflections are made, with a graceful
fallback for each kind of reflective material, so a cheaper level always
looks like something and never like a hole or a black surface. The level
picks **which pipeline** a reflective material draws with; shaders don't
branch on it.

## Levels

| Level | Cube-probe materials (pond, pool water) | Planar-reflective materials (mirrors) |
| --- | --- | --- |
| on | as authored | live capture each frame (the mirrors setting allows it) |
| baked_only | the probe bakes once and never refreshes; same pipeline | a cube baked once at the mirror, sampled by the reflected view ray: the "baked" variant |
| off | the "off" variant: the probe's face straight out from the surface (a pond: its top face), mapped onto the surface, the same from every view | the "off" variant: that baked cube's face straight out from the mirror, or a matte tint |

Start with **on / off** for cube probes; baked_only and mirrors follow.
The existing mirrors setting (`GraphicsSettings.mirrors.toggle`, resolution)
stays the switch for live mirror captures.

## Which materials the setting governs

Decided when a material definition is made, from what it's built on:

- **`MaterialBase.planar_reflective()`** (`MaterialBaseKind::PlanarReflective`,
  surfaces given a per-view reflection capture): governed, planar.
- **A definition with a `cube` input** (a CubeCamera; at most one per
  definition already): governed, cube probe.
- Everything else isn't, and never looks at the setting.

So `MaterialDefinition(...)` records its reflection class once; the renderer
consults the setting only for those definitions.

## Variants: a fragment per level

A governed definition names the fragment for a cheaper level beside its own:

```
MaterialDefinition(MaterialBase.wave_grid())
    .fragment("assets/shaders/pond-water.frag")
    .fragment_when_reflections("off", "assets/shaders/pond-water-flat.frag")
    .inputs({ ... environment: cube })
```

- Variants share the definition's inputs (the same uniform block and
  bindings), so material instances and their descriptor sets are unchanged;
  only the pipeline differs.
- **Fallback when a level has no variant:** the nearest richer level that
  has one (off without an "off" fragment draws as baked_only, then on). A
  definition that names nothing keeps drawing as authored at every level.
- Variants compile in the background like the main fragment
  (`CustomMaterialDefinition::prepare`'s material-compiler thread), on first
  need, so a level never chosen costs nothing.

## Renderer

- `CustomMaterialDefinition` (`custom_material.rs`) gains its reflection
  class and its variant fragments (each with its own compiled program).
- `prepare_custom_programs` (`vulkano_custom_materials.rs`) builds a
  pipeline per (definition, variant) as it does per definition now, and the
  draw path picks the variant for the current level from `VisualWorld`'s
  reflection level (`set_reflections_enabled` today, a level later). Per draw
  this is the pipeline it already looks up; no per-pixel branch, no new
  per-draw work.
- A level change rebuilds the draw cache's batches (they key by pipeline),
  as other material topology changes do; nothing else is rebuilt.
- Cube probes: baked_only stops refreshing CubeCameras after their first
  bake; off keeps that one bake (the off variant samples it).

## Settings surface (in place)

- `GraphicsSettingsSystem::reflections_enabled`, published to
  `VisualWorld::set_reflections_enabled`.
- MMS `GraphicsSettings.reflections.toggle(bool)` / `.enabled()`, and a
  "Reflections" row in the graphics settings panel.
- Becomes `GraphicsSettings.reflections.level("on" | "baked_only" | "off")`
  when the third level lands (toggle and enabled kept as on/off).

## Slices

1. **Variants and on/off for cube probes:** the reflection class at
   definition time, `fragment_when_reflections`, per-variant pipelines and
   selection, and `pond-water-flat.frag` for the pond and
   `pool_cube_water.mms` (both use pond-water.frag). Desktop renderer; the
   Android scene renderer gets the same variant selection when it draws
   cube-probe materials.
2. **baked_only** for cube probes (stop refreshing after the first bake) and
   the three-way setting.
3. **Mirrors:** planar-reflective definitions' baked and off variants, the
   mirror's baked cube, and live capture off below on.
4. **Other reflective shaders** as they move onto material definitions
   (`pool-water.frag`, `pool-water-cube.frag`, `ocean.frag`).

## Measure

The pond and pool are already cheap (one cube read from a probe baked once),
so off saves little there; the real costs are live mirror captures (an extra
view of the scene) and refreshing probes, which baked_only and the mirror
variants remove. Check the GPU time with the washroom mirror visible at each
level once slice 3 lands.

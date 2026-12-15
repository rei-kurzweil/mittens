# Instanced text glyphs

## Finding

Draw censuses in Radio Morning (`benchmarks/draws-1797300385.mms` and
after, `src/engine/graphics/draw_census.rs`) put text at 57 to 70% of all
draw calls: 544 to 784 glyphs in 488 to 681 draw calls per view, about 1.15
glyphs a call. CPU draw recording was 7.5 to 8.4 ms a frame there, with the
GPU at 2.3 to 4.6 ms: the frame is bound by submitting draws, and text is
most of them.

## Why glyphs don't batch

A draw batches instances that share program (`MaterialHandle`), material
instance, mesh and texture. Glyphs differ in three of those:

1. **Every text block has its own material definition, and definitions
   aren't shared.** `configure_sdf_material` (`text_system.rs`) adds a fresh
   `MaterialDefinitionComponent` (font-sdf.frag; threshold, smooth_edges)
   under each text block. `MaterialSystem` calls
   `CustomMaterialDefinition::prepare` for each one (a background compile of
   font-sdf.frag every time), and `MaterialRegistry::register_custom_definition`
   gives each its own program handle, for which the renderer builds its own
   pipeline (`prepare_custom_programs`). About 100 text blocks: about 100
   compiles and pipelines of the same shader, and glyphs of different blocks
   never share a program.
2. **Each text block has its own material instance** (its own
   `MaterialComponent`), so even with one definition, blocks wouldn't share
   an instance. Within a block all glyphs do share one (the test
   `sdf_glyphs_share_a_custom_material_and_use_the_sdf_atlas`).
3. **A glyph's letter is in its mesh.** Each glyph is a
   `RenderableComponent::square()` with a `UVComponent`; `RenderableSystem`
   bakes those UVs into a cloned mesh, cached per distinct UV set
   (`uv_mesh_cache`). Every distinct letter is a different mesh.

So a glyph batches only with repeats of its letter in its own block: about
one draw per glyph. A fourth limit to check: the opaque stream forms batches
from runs of matching instances in its order; glyphs interleaved with other
renderables would still split runs.

## Plan

1. **Share equal custom definitions** (engine-wide, not just text):
   `MaterialRegistry` interns custom definitions by (fragment URI, fields,
   base), and `MaterialSystem` reuses a prepared `CustomMaterialDefinition`
   for an equal key instead of compiling again. Every text block then shares
   one definition, program and pipeline; any scene that builds equal
   definitions in a loop benefits too.
2. **Share equal material instances**: instances interned by (definition,
   values, environment), copy-on-write when a source's values change
   (`set_input` on one source moves just that source to its own instance).
   Text blocks with equal settings then share one instance: glyph draws fall
   to about one per distinct letter in view (dozens, not hundreds).
3. **Per-instance glyph rectangle**: all glyphs share the unit-quad mesh, each
   instance carrying its atlas rectangle (UV offset and scale) in the
   per-instance data, applied by the text material's vertex stage; the UV
   bake stays for authored UV overrides. Text then draws in a handful of
   calls (one per atlas, program and phase, plus clip regions). Must not add
   per-draw work for other materials.
4. **Check the batch order** keeps glyph runs together (clip regions
   excepted), then **measure** with the census and a recording after each
   step.

Combining text into meshes (per line, so editable text or partial updates
rebuild one line) is the fallback if instancing can't get there.

## Done: one shared mesh per text (default)

`TextComponent::separate_glyphs` (MMS `Text.separate_glyphs(bool)`),
default false. By default the text system lays a block out as glyph quads in
unit space and spawns one renderable with a `MeshComponent` keyed
`text_run:<hash of atlas and quads>` under a transform scaled by the font
size (`TextSystem::spawn_glyph_run`). `graphics/glyph_runs.rs` builds that
mesh when the renderable system first resolves the key (as imported meshes
are), shares it between every block with the same content (each its own
instance: equal labels can batch), and frees it (a transient mesh) once the
last renderable drawing it is removed, so changing text doesn't pile up
meshes. Text inputs, `separate_glyphs(true)` and the deprecated
TextShadow keep one renderable per glyph.

`examples/profile-text.rs` compares the two:

```
cargo run --release --example profile-text -- separate 480 100 10
cargo run --release --example profile-text -- combined 480 100 10
```

(case, frames, text blocks, blocks changing every frame): update and
prepare times, components, renderer instances, meshes registered and
uploaded. Draw calls come from the in-headset census.

## Done: shared material definitions, one SDF material for runs

- Equal custom definitions share one registration (one compile, one
  program): `custom_definition_key` (fragment, fields, base, opaque bucket),
  `MaterialRegistry::share_custom_definition` checked by `MaterialSystem`
  before compiling; retired with the last source that uses it. Engine-wide.
- Material instances aren't merged in general: `VisualWorld` tracks consumers
  per instance and unbinds them all when a source goes
  (`remove_material_source`), so sharing one instance between sources needs
  per-source consumer tracking first. Text doesn't need it: a run's
  renderable resolves its material through `material_scope` to one shared
  SDF font material (`TextSystem::shared_sdf_material`), so every default
  SDF run uses one instance; equal texts' runs (same mesh, material,
  texture) can batch into one instanced draw.

## Benchmark before choosing

Instanced glyphs give the fewest draws but keep every glyph an entity (a
renderable, transform and children, and a renderer instance); a combined mesh
per text block is one draw and one instance per block but rebuilds on text
change. Measure both on one scene (about 100 blocks of about 8 glyphs, some
static, some changing every frame): today's per-letter meshes; equal
definitions and instances shared, glyphs separate; one combined mesh per
block (the default, with `separate_glyphs(true)` keeping individual glyphs,
which text inputs need for caret and glyph hits); per-instance UVs once they
exist. A CPU probe (update, prepare, components, instances) and the Vulkan
profile harness (draw recording, GPU time, draw calls), since recording is
where text costs us.

`TextShadowComponent` is deprecated and will be removed; no text path needs
to keep it working.

## Also from the census

- Idle effects drawn at zero scale: laser beams (96 to 152 draws), muzzle
  flash cones and halos, the machine pistol's heat halo. Now hidden with
  `set_rendered(false)` between uses instead. Remaining zero-scale effects
  (glow_burst rays, plasma muzzle flash, overheat puffs, rocket and plasma
  explosions) are glow splats, which batch cheaply; move them to the same
  pattern when touched.
- The census credits engine-made nodes ("__text_block") past to their real
  owner, so the next census shows which texts (fps panel, gun ammo counters,
  monitors, map labels) are the most.

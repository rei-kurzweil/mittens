# MMS component guide

This is the canonical catalog of concrete engine components and their current Meow Meow Script (MMS) exposure. The Rust implementation is authoritative; this guide deliberately links to it instead of duplicating builder and field APIs that change frequently.

MMS status means:

- **Directly constructible** — the component's canonical MMS name is in `SUPPORTED_COMPONENT_NAMES`.
- **Available through an alias** — MMS constructs this Rust type under a different public name.
- **Engine-only** — runtime systems may create or use it, but MMS cannot construct it directly. Its example shows the closest supported relationship and is not proposed syntax.

Every `mms parse-only` fence is syntax-checked by documentation tests. Fences marked `mms runnable` are also evaluated in an isolated world with render assets.

For common composition patterns, see the [MMS language guide](../../../crates/meow-meow-script/docs/guide/language.md). For signal semantics and the exhaustive signal catalog, see the [MMS signal guide](signals.md).

## Transforms and scene graph

### `BoundsComponent`
<!-- catalog:component source="BoundsComponent" mms="direct" names="Bounds" -->
Carries bounds state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Transform and bounds systems; transform update/removal intents and `ParentChanged` are relevant.
**Directly constructible** as `Bounds`. Sources: [Rust implementation](../../../src/engine/ecs/component/bounds.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Bounds {}
```

### `FitBoundsComponent`
<!-- catalog:component source="FitBoundsComponent" mms="direct" names="FitBounds" -->
Carries fit bounds state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Transform and bounds systems; transform update/removal intents and `ParentChanged` are relevant.
**Directly constructible** as `FitBounds`. Sources: [Rust implementation](../../../src/engine/ecs/component/fit_bounds.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
FitBounds {}
```

### `GroupComponent`
<!-- catalog:component source="GroupComponent" mms="direct" names="Group" -->
Marks its parent transform as one clickable unit for the editor. A click on any renderable under a transform with a `Group {}` child selects that transform (the nearest such ancestor) instead of the clicked part's own transform, so a platform's meshes, far box and collider move together under the gizmo. It does no transforming itself.
**Directly constructible** as `Group`. Sources: [Rust implementation](../../../src/engine/ecs/component/group.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
T.position(4.0, 0.0, 2.0) { name = "ring_block_3" Group {} R.cube() {} }
```

### `TransformComponent`
<!-- catalog:component source="TransformComponent" mms="direct" names="Transform" -->
Stores local translation, rotation, and scale and the derived world transform used by scene traversal. Use it when a tree needs this state or behavior. Transform and bounds systems; transform update/removal intents and `ParentChanged` are relevant.
**Directly constructible** as `Transform`. Sources: [Rust implementation](../../../src/engine/ecs/component/transform.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms runnable
Transform {}
```

`transform.set_rendered(false)` stops everything under the transform from
drawing (it keeps its state, scripts and collision); `set_rendered(true)`
draws it again. Renderables added under it while it's off start hidden.
Lights under it stop lighting the scene too (they leave the light buffer
and its 64-light limit) and come back with it.

`transform.local_bounds()` returns `{ min = [x, y, z], max = [x, y, z] }`
for descendant renderable geometry in that transform's local frame. Nested
transforms are included; the queried root's own position, rotation, and scale
are excluded. It returns `null` for an empty subtree or while any GLTF import
or renderable's cached bounds are still pending, rather than a partial box.
These are cached mesh bounds, not exact bounds of a skinned animation pose.

Keep the model in a dedicated transform if effects, debug visuals, or other
geometry should not count toward its bounds. Since imported GLTF nodes are
attached to their transform anchor, query that anchor rather than the GLTF
component itself. For example, poll until ready and calculate a front-facing
attachment offset once:

```mms parse-only
let model_box = model_root.local_bounds()
if model_box {
    let front_z = model_box["min"][2] - 0.10
}
```

### `TransformGizmoComponent`
<!-- catalog:component source="TransformGizmoComponent" mms="direct" names="TransformGizmo" -->
Carries transform gizmo state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Transform and bounds systems; transform update/removal intents and `ParentChanged` are relevant.
**Directly constructible** as `TransformGizmo`. Sources: [Rust implementation](../../../src/engine/ecs/component/gizmo.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TransformGizmo {}
```

### `TransformGizmoRotateComponent`
<!-- catalog:component source="TransformGizmoRotateComponent" mms="direct" names="TransformGizmoRotate" -->
Carries transform gizmo rotate state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Transform and bounds systems; transform update/removal intents and `ParentChanged` are relevant.
**Directly constructible** as `TransformGizmoRotate`. Sources: [Rust implementation](../../../src/engine/ecs/component/gizmo.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TransformGizmoRotate {}
```

### `TransformGizmoScaleComponent`
<!-- catalog:component source="TransformGizmoScaleComponent" mms="direct" names="TransformGizmoScale" -->
Carries transform gizmo scale state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Transform and bounds systems; transform update/removal intents and `ParentChanged` are relevant.
**Directly constructible** as `TransformGizmoScale`. Sources: [Rust implementation](../../../src/engine/ecs/component/gizmo.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TransformGizmoScale {}
```

### `TransformGizmoTranslateComponent`
<!-- catalog:component source="TransformGizmoTranslateComponent" mms="direct" names="TransformGizmoTranslate" -->
Carries transform gizmo translate state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Transform and bounds systems; transform update/removal intents and `ParentChanged` are relevant.
**Directly constructible** as `TransformGizmoTranslate`. Sources: [Rust implementation](../../../src/engine/ecs/component/gizmo.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TransformGizmoTranslate {}
```

### `TransformGizmoTranslatePlaneComponent`
<!-- catalog:component source="TransformGizmoTranslatePlaneComponent" mms="direct" names="TransformGizmoTranslatePlane" -->
Marks a planar translation handle and its locked axis. **Directly constructible** as
`TransformGizmoTranslatePlane`. Sources: [Rust implementation](../../../src/engine/ecs/component/gizmo.rs)
and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TransformGizmoTranslatePlane.xy() {}
```

### `TransformOperatorComponent`
<!-- catalog:component source="TransformOperatorComponent" mms="direct" names="TransformOperator" -->
A transform operator (short name `TOP`): rewrites the transform stream inherited by the children nested beneath it without touching the transforms it reads. One component covers what used to be separate pipeline components: `fork_trs()` with per-channel `drop`, `smooth` and ancestor sampling, `parent(source)` re-parenting, `inverse_local(source)`, `camera_specific(mode)`, `fit`, `hinge`, `sample_translation`, and `left`/`right` eye splits.
**Directly constructible** as `TransformOperator`. Sources: [Rust implementation](../../../src/engine/ecs/component/transform_operator.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TOP.fork_trs().smooth("rotation", 220.0) { T {} }
```

## Rendering and appearance

### `AmbientOcclusionComponent`
<!-- catalog:component source="AmbientOcclusionComponent" mms="direct" names="AmbientOcclusion" -->
Bakes ambient occlusion for the `CombineMesh` it is attached to: proximity between nearby surfaces, and darkening around concave creases. By default (`vertices()`) the result is kept in the vertices, adding some where the shading needs them, so the surface can have a texture of its own. `texcoord0()` makes an automatic UV atlas instead, replaces `uv0` and uses the AO image as the surface's only texture; use it for high-poly meshes. Flat-shaded `vertex_lambert` materials don't show AO kept in the vertices. Builders: `vertices`, `texcoord0`, `resolution`, `strength`, `proximity_radius`, `cavity_radius`, `cavity_angle`, `one_sided`, and `debug_checker` / `debug_proximity` / `debug_cavity`. Design: [AO baking task](../../task/ambient-occlusion-baking.md).
**Directly constructible** as `AmbientOcclusion`. Sources: [Rust implementation](../../../src/engine/ecs/component/ambient_occlusion.rs), [bake](../../../src/engine/graphics/ao_bake/mod.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AmbientOcclusion.vertices().proximity_radius(1.2)
```

### `BackgroundColorComponent`
<!-- catalog:component source="BackgroundColorComponent" mms="direct" names="BackgroundColor" -->
Carries background color state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `BackgroundColor`. Sources: [Rust implementation](../../../src/engine/ecs/component/background_color.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
BackgroundColor {}
```

### `BackgroundComponent`
<!-- catalog:component source="BackgroundComponent" mms="direct" names="Background" -->
Carries background state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Background`. Sources: [Rust implementation](../../../src/engine/ecs/component/background.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Background {}
```

### `BloomComponent`
<!-- catalog:component source="BloomComponent" mms="direct" names="Bloom" -->
Carries bloom state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Bloom`. Sources: [Rust implementation](../../../src/engine/ecs/component/bloom.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Bloom {}
```

### `BlurPassComponent`
<!-- catalog:component source="BlurPassComponent" mms="direct" names="BlurPass" -->
Carries blur pass state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `BlurPass`. Sources: [Rust implementation](../../../src/engine/ecs/component/blur_pass.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
BlurPass {}
```

### `ColorComponent`
<!-- catalog:component source="ColorComponent" mms="direct" names="Color" -->
Carries color state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Color`. Sources: [Rust implementation](../../../src/engine/ecs/component/color.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Color {}
```

### `EmissiveComponent`
<!-- catalog:component source="EmissiveComponent" mms="direct" names="Emissive" -->
Carries emissive state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Emissive`. Sources: [Rust implementation](../../../src/engine/ecs/component/emissive.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Emissive {}
```

### `EmissivePassComponent`
<!-- catalog:component source="EmissivePassComponent" mms="direct" names="EmissivePass" -->
Carries emissive pass state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `EmissivePass`. Sources: [Rust implementation](../../../src/engine/ecs/component/emissive_pass.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
EmissivePass {}
```

### `GLTFComponent`
<!-- catalog:component source="GLTFComponent" mms="direct" names="GLTF" -->
Carries gltf state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Directly constructible** as `GLTF`. Sources: [Rust implementation](../../../src/engine/ecs/component/gltf.rs) and [MMS registry](../../../src/scripting/component_registry.rs).

Models are expected in meters. `.default_height_if_outside(min, max, target)`
handles ones that are not: when the rest-pose height of the scene's meshes is
under `min` or over `max` meters (an MMD model in ~8 cm units is about 20 m
tall), one uniform scale to `target` is baked into the loaded data
(vertex positions, morph position deltas, skin inverse binds and node
translations), not added as a transform. Skinned meshes are measured through
their bind pose, so meshes stored sideways measure upright. An asset inside
the range loads unchanged.
```mms parse-only
GLTF {}
GLTF("assets/models/avatar.glb").default_height_if_outside(1.0, 3.0, 1.7) {}
```

### `LodComponent`
<!-- catalog:component source="LodComponent" mms="direct" names="LOD" -->
Level of detail. `LOD { ... }` draws its children (level 0, the full detail) near the viewer; each `LOD.level(d)` child inside it is a simpler version drawn from `d` metres on instead, nearest first, and an empty `LOD.level(d) {}` draws nothing from there. Levels are switched by drawing only (never rebuilt), measured from the XR rig or the window camera. `hysteresis(m)` is how far past a boundary the viewer must go before the level changes (default 5% of its distance); `radius(r)` measures to a sphere round the LOD's origin, for long things such as a stretch of track. An LOD inside another's level counts only while that level is drawn, and picks its level the frame it's revealed. Hidden levels keep their collision, so keep collision outside the LOD. The graphics settings' LOD distance scale (`GraphicsSettings.lod.set_distance_scale`) multiplies every boundary. Design: [level of detail task](../../task/level-of-detail.md).
**Directly constructible** as `LOD`. Sources: [Rust implementation](../../../src/engine/ecs/component/lod.rs), [system](../../../src/engine/ecs/system/lod_system.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
LOD.radius(20.0) {
    T { R.cube() {} }
    LOD.level(40.0) { T { R.cube() {} } }
    LOD.level(150.0) {}
}
```

### `MeshComponent`
<!-- catalog:component source="MeshComponent" mms="direct" names="Mesh" -->
Carries mesh state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Mesh`. Sources: [Rust implementation](../../../src/engine/ecs/component/mesh.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Mesh {}
```

### `MirrorComponent`
<!-- catalog:component source="MirrorComponent" mms="direct" names="Mirror" -->
Carries mirror state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Mirror`. Sources: [Rust implementation](../../../src/engine/ecs/component/mirror.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Mirror {}
```

### `NormalVisualisationComponent`
<!-- catalog:component source="NormalVisualisationComponent" mms="direct" names="NormalVis" -->
Carries normal visualisation state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Normal Visualisation engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `NormalVis`. Sources: [Rust implementation](../../../src/engine/ecs/component/normal_visualisation.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
NormalVis {}
```

### `OpacityComponent`
<!-- catalog:component source="OpacityComponent" mms="direct" names="Opacity" -->
Carries opacity state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Opacity`. Sources: [Rust implementation](../../../src/engine/ecs/component/opacity.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Opacity {}
```

### `OverlayComponent`
<!-- catalog:component source="OverlayComponent" mms="direct" names="Overlay" -->
Carries overlay state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Overlay engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Overlay`. Sources: [Rust implementation](../../../src/engine/ecs/component/overlay.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Overlay {}
```

### `RenderGraphComponent`
<!-- catalog:component source="RenderGraphComponent" mms="direct" names="RenderGraph" -->
Carries render graph state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `RenderGraph`. Sources: [Rust implementation](../../../src/engine/ecs/component/render_graph.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
RenderGraph {}
```

### `RenderableComponent`
<!-- catalog:component source="RenderableComponent" mms="direct" names="Renderable" -->
Describes drawable geometry and material state consumed by the renderable system. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Renderable`. Sources: [Rust implementation](../../../src/engine/ecs/component/renderable.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Renderable.cube()
```

### `RefractionComponent`
<!-- catalog:component source="RefractionComponent" mms="direct" names="Refraction" -->
Selects sharp screen-space refraction for its immediate parent renderable. `Color.rgba` supplies
the transmission tint and compositing alpha. IOR must be at least `1.0`; thickness and strength are
non-negative; edge fade is measured in normalized viewport coordinates and lies in `0.0..=0.5`.
**Directly constructible** as `Refraction`. Sources: [Rust implementation](../../../src/engine/ecs/component/transmission.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Renderable.cube() {
    Color.rgba(0.85, 0.95, 1.0, 0.75)
    Refraction.ior(1.45).thickness(0.08).strength(1.0).edge_fade(0.02)
}
```

### `RoughTransmissionComponent`
<!-- catalog:component source="RoughTransmissionComponent" mms="direct" names="RoughTransmission" -->
Selects filtered screen-space transmission for its immediate parent renderable. It shares the
sharp-refraction inputs and adds roughness in `0.0..=1.0`; `Color.rgba` supplies tint and alpha.
Attach at most one `Refraction` or `RoughTransmission` component to a renderable.
**Directly constructible** as `RoughTransmission`. Sources: [Rust implementation](../../../src/engine/ecs/component/transmission.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Renderable.cube() {
    Color.rgba(0.85, 0.95, 1.0, 0.75)
    RoughTransmission.ior(1.45).thickness(0.08).strength(1.0).edge_fade(0.02).roughness(0.4)
}
```

### `RendererSettingsComponent`
<!-- catalog:component source="RendererSettingsComponent" mms="direct" names="RendererSettings" -->
Carries renderer settings state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `RendererSettings`. Sources: [Rust implementation](../../../src/engine/ecs/component/renderer_settings.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
RendererSettings {}
```

### `RendererStatsComponent`
<!-- catalog:component source="RendererStatsComponent" mms="direct" names="RendererStats" -->
Carries renderer stats state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `RendererStats`. Sources: [Rust implementation](../../../src/engine/ecs/component/renderer_stats.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
RendererStats {}
```

### `StencilClipComponent`
<!-- catalog:component source="StencilClipComponent" mms="direct" names="StencilClip" -->
Carries stencil clip state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `StencilClip`. Sources: [Rust implementation](../../../src/engine/ecs/component/stencil_clip.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
StencilClip {}
```

### `TextureComponent`
<!-- catalog:component source="TextureComponent" mms="direct" names="Texture" -->
Carries texture state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `Texture`. Sources: [Rust implementation](../../../src/engine/ecs/component/texture.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Texture {}
```
`Texture.camera(camera)` samples a capture-target `Camera3D`'s last capture (see `Camera3DComponent`).

### `TextureFilteringComponent`
<!-- catalog:component source="TextureFilteringComponent" mms="direct" names="TextureFiltering" -->
Carries texture filtering state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `TextureFiltering`. Sources: [Rust implementation](../../../src/engine/ecs/component/texture_filtering.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TextureFiltering {}
```

### `TransparentCutoutComponent`
<!-- catalog:component source="TransparentCutoutComponent" mms="direct" names="TransparentCutout" -->
Carries transparent cutout state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Transparent Cutout engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `TransparentCutout`. Sources: [Rust implementation](../../../src/engine/ecs/component/transparent_cutout.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TransparentCutout {}
```

### `UVComponent`
<!-- catalog:component source="UVComponent" mms="direct" names="UV" -->
Carries u v state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `UV`. Sources: [Rust implementation](../../../src/engine/ecs/component/uv.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
UV {}
```

### `CombineMeshComponent`
<!-- catalog:component source="CombineMeshComponent" mms="direct" names="CombineMesh" -->
Consolidates the static renderables below it into one system-owned visual, so a large static set draws as one mesh. The first descendant renderable's material is used for the batch; `keep_transforms()` keeps the source transforms in the tree.
**Directly constructible** as `CombineMesh`. Sources: [Rust implementation](../../../src/engine/ecs/component/combine_mesh.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
CombineMesh { T.position(0.0, 0.0, 0.0) { R.cube() {} } T.position(2.0, 0.0, 0.0) { R.cube() {} } }
```

### `UnlitComponent`
<!-- catalog:component source="UnlitComponent" mms="direct" names="Unlit" -->
Selects a lighting-independent, non-emissive material for standard renderables in the owning scope. Color, opacity and texture inputs still apply; lighting and bloom do not. A nearer material declaration overrides it.
**Directly constructible** as `Unlit`. Sources: [Rust implementation](../../../src/engine/ecs/component/unlit.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
R.cube() { Unlit {} Color.rgb(0.2, 0.6, 0.9) {} }
```

### `MaterialBaseComponent`
<!-- catalog:component source="MaterialBaseComponent" mms="direct" names="MaterialBase" -->
Names the built-in material base (pipeline family) a `MaterialDefinition` builds on.
**Directly constructible** as `MaterialBase`. Sources: [Rust implementation](../../../src/engine/ecs/component/material.rs), [MMS registry](../../../src/scripting/component_registry.rs) and [configured registry](../../../src/scripting/configured_registry.rs).
```mms parse-only
MaterialBase {}
```

### `MaterialDefinitionComponent`
<!-- catalog:component source="MaterialDefinitionComponent" mms="direct" names="MaterialDefinition" -->
A custom material program: its base, fragment program, opaque bucket and declared inputs. `MaterialDefinition.anime()` and `.toon()` select built-in shading models.
**Directly constructible** as `MaterialDefinition`. Sources: [Rust implementation](../../../src/engine/ecs/component/material.rs), [MMS registry](../../../src/scripting/component_registry.rs) and [configured registry](../../../src/scripting/configured_registry.rs).
```mms parse-only
MaterialDefinition {}
```

### `MaterialComponent`
<!-- catalog:component source="MaterialComponent" mms="direct" names="Material" -->
One instance of a `MaterialDefinition` with its input values, optionally sampling a CubeCamera environment. `set_input` and `get_input` change and read values at runtime.
**Directly constructible** as `Material`. Sources: [Rust implementation](../../../src/engine/ecs/component/material.rs), [MMS registry](../../../src/scripting/component_registry.rs) and [configured registry](../../../src/scripting/configured_registry.rs).
```mms parse-only
Material {}
```

### `ImplicitSurfaceComponent`
<!-- catalog:component source="ImplicitSurfaceComponent" mms="direct" names="ImplicitSurface" -->
Meshes a signed-distance field over a local box: the `ImplicitSphere` children below it are blended (optionally with a smooth-min radius), optionally clipped by a floor plane, and polygonised at `voxel_size`. UVs come from local x and z.
**Directly constructible** as `ImplicitSurface`. Sources: [Rust implementation](../../../src/engine/ecs/component/implicit_surface.rs), [MMS geometry registry](../../../src/scripting/registries/geometry_registry.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
ImplicitSurface { ImplicitSphere.radius(0.85) {} }
```

### `ImplicitSphereComponent`
<!-- catalog:component source="ImplicitSphereComponent" mms="direct" names="ImplicitSphere" -->
One sphere primitive in the field of its parent `ImplicitSurface`, placed by its nearest transform.
**Directly constructible** as `ImplicitSphere`. Sources: [Rust implementation](../../../src/engine/ecs/component/implicit_surface.rs), [MMS geometry registry](../../../src/scripting/registries/geometry_registry.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
ImplicitSphere.radius(0.85) {}
```

## Lighting

### Anime and Toon materials

Built-in Anime and Toon shading are material definitions, applied with a
`Material` that wraps or sits beside the meshes it shades. The nearest
`Material` wins, so a local one overrides an inherited one.
`MaterialDefinition.anime()` accepts `shade_color`, `shade_strength`,
`shade_threshold`, `lit_threshold`, `rim_color`, `rim_strength`, and
`rim_power` inputs; unset inputs use the definition defaults.
`MaterialDefinition.toon()` takes no inputs. A retained material reads and
edits inputs live with `get_input(name)` and `set_input(name, value)`.

```mms parse-only
Material(MaterialDefinition.anime()).inputs({ shade_strength = 0.5 rim_strength = 0.38 }) {
    R.cube() {}
    R.sphere() { Material(MaterialDefinition.toon()) }
}
```

The former `Shading` and `AnimeShading` components have been removed. Replace
`Shading.anime().shade_strength(0.5)` with
`Material(MaterialDefinition.anime()).inputs({ shade_strength = 0.5 })`, and
`get_`/`set_shade_strength` with `get_input`/`set_input("shade_strength", ...)`.
`set_input` does not clamp or reorder thresholds; see
[anime_shading_controls.mms](../../../assets/components/ui/anime_shading_controls.mms)
for the ranges the old setters enforced.

### `ToonOutlineComponent`
<!-- catalog:component source="ToonOutlineComponent" mms="direct" names="ToonOutline" -->

Adds a batched inverted-hull outline to a renderable or to descendant renderables. When attached to
a `GLTF`, the importer projects the modifier onto each generated primitive. `width` is expressed in
world-space engine units and `color` is RGBA. Sources: [Rust implementation](../../../src/engine/ecs/component/toon_outline.rs), [MMS registry](../../../src/scripting/component_registry.rs), and [implementation notes](../../task/toon-outline-component-and-shared-deformation.md).

```mms parse-only
ToonOutline.width(0.012).color([0.015, 0.008, 0.025, 1.0]) {
    R.cube() {}
}
```

### `LightQuantizationComponent`
<!-- catalog:component source="LightQuantizationComponent" mms="direct" names="LightQuantization" -->
Carries light quantization state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `LightQuantization`. Sources: [Rust implementation](../../../src/engine/ecs/component/light_quantization.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
LightQuantization {}
```

## Input, interaction, and selection

### `GestureCoordTypeComponent`
<!-- catalog:component source="GestureCoordTypeComponent" mms="direct" names="GestureCoordType" -->
Carries gesture coord type state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Raycast, pointer, and gesture systems; `RayIntersected`, `DragStart`, `DragMove`, `DragEnd`, and `Click` are relevant.
**Directly constructible** as `GestureCoordType`. Sources: [Rust implementation](../../../src/engine/ecs/component/gesture_coord_type.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
GestureCoordType {}
```

### `InputComponent`
<!-- catalog:component source="InputComponent" mms="direct" names="Input" -->
Drives a direct child Transform from desktop input. `enabled` is the master pose-driver gate;
`translation_enabled` independently gates WASD/R/F locomotion, and `rotation_enabled`
independently gates mouse, arrow, and Q/E rotation. Live scripts can call
`set_translation_enabled(bool)` and `set_rotation_enabled(bool)` without disabling the other
channel. The compatibility `InputTransformMode.rotation_disabled()` setting remains an additional
rotation gate.
**Directly constructible** as `Input`. Sources: [Rust implementation](../../../src/engine/ecs/component/input.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Input.speed(2.0).translation_enabled(true).rotation_enabled(true) {}
```

### `InputTransformModeComponent`
<!-- catalog:component source="InputTransformModeComponent" mms="direct" names="InputTransformMode" -->
Carries input transform mode state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Input Transform Mode engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `InputTransformMode`. Sources: [Rust implementation](../../../src/engine/ecs/component/input_transform_mode.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
InputTransformMode {}
```

### `InputXRComponent`
<!-- catalog:component source="InputXRComponent" mms="direct" names="InputXR" -->
Carries input xr state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Camera/XR systems; registration intents and XR button/axis events are relevant.
**Directly constructible** as `InputXR`; `InputVR` is also accepted as a compatibility alias. Sources: [Rust implementation](../../../src/engine/ecs/component/input_xr.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
InputXR {}
```

### `InputXRGamepadComponent`
<!-- catalog:component source="InputXRGamepadComponent" mms="direct" names="InputXRGamepad" -->
Carries input xr gamepad state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Camera/XR systems; registration intents and XR button/axis events are relevant.
**Directly constructible** as `InputXRGamepad`; compatibility aliases are `InputXrGamepad`, `InputVRGamepad`, and `InputVrGamepad`. Sources: [Rust implementation](../../../src/engine/ecs/component/input_xr_gamepad.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
InputXRGamepad {}
```

### `VelocityComponent`
<!-- catalog:component source="VelocityComponent" mms="direct" names="Velocity" -->
`Velocity { T { ... } }` drives its single immediate child transform. It
stores linear velocity in the nearest transform ancestor's local axes (or
world axes when there is no ancestor) and integrates it at a fixed step.
`linear()` reads the current `[x, y, z]` velocity in that stored frame.
`translate(delta)` uses the ancestor's orientation by default; a configured
`rotation_basis` can instead use a referenced `InputXR` rig's active eye
heading, and `horizontal()` removes pitch from that command. `translate_world`
accepts a world-axis delta but still stores it in the parent-local frame.
Gravity and contact are not part of this component. Sources: [Rust implementation](../../../src/engine/ecs/component/velocity.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Velocity { T { name = "motion_root" } }
```

### `OptionComponent`
<!-- catalog:component source="OptionComponent" mms="direct" names="Option" -->
Carries option state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Option engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Option`. Sources: [Rust implementation](../../../src/engine/ecs/component/option.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Option {}
```

### `PointerComponent`
<!-- catalog:component source="PointerComponent" mms="direct" names="Pointer" -->
Carries pointer state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Raycast, pointer, and gesture systems; `RayIntersected`, `DragStart`, `DragMove`, `DragEnd`, and `Click` are relevant.
**Directly constructible** as `Pointer`. Sources: [Rust implementation](../../../src/engine/ecs/component/pointer.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Pointer.min_grab_distance(0.05) {}
Pointer.debug_enable(true) {}
```

Controller/hand pointers default to 0.05 m grab clearance. Desktop-camera and XR-head
pointers default to 0.2 m. `min_grab_distance` overrides that value per pointer. While a desktop
pointer levitates something, the mouse wheel moves it away (up) or closer (down), from 0 to 3 m.
`debug_enable(true)` is the generic per-pointer diagnostics switch. Its first diagnostic is a
visualization of the active start-ray drag-mapping surface; the surface exists only for that
pointer's active drag and is removed when the gesture ends.

### `GrabbableComponent`
<!-- catalog:component source="GrabbableComponent" mms="direct" names="Grabbable" -->

`Grabbable`, `Grabbable.on()`, and `Grabbable.parent()` mark transforms for attachment-style
grabbing. XR grip and desktop left mouse temporarily reparent the resolved target beneath the
pointer-driving transform while preserving world pose; release restores the original parent.
`set_enabled(bool)` switches it at runtime (a disabled one starts no new grabs; a grab in
progress finishes) and `is_enabled()` reads it. A downed raider's gun uses this: its Grabbable
is off until the raider goes down.
A left-hand or desktop grip gets a mounted rider off, wherever it points, except at a
`Grabbable.while_mounted(true)`: that is held instead (a steering wheel).
**Directly constructible** as `Grabbable`. Sources: [Rust implementation](../../../src/engine/ecs/component/grabbable.rs) and [MMS registry](../../../src/scripting/component_registry.rs).

```mms parse-only
T { Grabbable {} }
```

### `RiderComponent`
<!-- catalog:component source="RiderComponent" mms="direct" names="Rider" -->

`Rider` declares the alignment anchor, movement root, and automatic locomotion input for a
participant that can enter a `Mountable`. References accept selectors or live component objects.
The attachment system preserves XR tracking while suppressing only the referenced built-in
locomotion mapping during a mount.
**Directly constructible** as `Rider`. Sources: [Rust implementation](../../../src/engine/ecs/component/rider.rs) and [MMS registry](../../../src/scripting/component_registry.rs).

```mms parse-only
Rider
    .anchor("[name='rider_anchor']")
    .movement_root("[name='locomotion_root']")
    .input("[name='pedestrian_input']") {}
```

### `RoomComponent`
<!-- catalog:component source="RoomComponent" mms="direct" names="Room" -->

`Room.region(zone) { contents }` is a room in a `RoomGraph`: everything in its subtree is drawn
only while the room is loaded, and keeps its state, scripts and collision while not. Its region
zones (`.region(zone)`, any number) decide when the viewer is in it; a room with none (an
"outside") becomes current only through the graph's `set_current`. `.with(room)` also loads
another room while this one is current, one way. `.label("...")` names it on maps. `loaded()`
answers whether it's loaded now; it emits `RoomLoaded` on itself when that changes.
`adopt(node)` moves the room into `node`'s place in the tree and `node` under it, so a view built
elsewhere (in another frame) becomes the room's contents without moving.
**Directly constructible** as `Room`. Sources: [Rust implementation](../../../src/engine/ecs/component/room.rs) and [MMS registry](../../../src/scripting/registries/room_registry.rs).

```mms parse-only
let lobby_zone = Zone.cube([4.0, 2.0, 4.0]) {}
let lobby = Room.region(lobby_zone) {}
lobby
```

### `RoomGraphComponent`
<!-- catalog:component source="RoomGraphComponent" mms="direct" names="RoomGraph" -->

`RoomGraph.load_distance(n).link(a, b, part?)` joins rooms: the rooms within `n` links of the
viewer's room are loaded, the rest hidden. The **Room depth** graphics setting
(`GraphicsSettings.rooms.load_offset()`, -2 to +3) adds to every graph's `n`, kept within the
graph's `.min_load_distance(m)` (default 1, or 0 when `n` is 0) and `.max_load_distance(m)`
(default none). The viewer is the active camera (the XR head in VR),
tested against the rooms' regions each frame; leaving every region keeps the current room. A
link's optional `part` (a door, a grate between the rooms) is drawn while either room is loaded;
a fourth argument is reserved for per-link data. Methods: `current()`, `loaded(room)`,
`distance(room)` (links from the current room, -1 if unreachable), `rooms()` (records of `room`,
`name`, `label`, `links`, `loaded`, `boxes`: region boxes in world space), `links()`,
`locate(point)`, `set_current(room)`, `hold(room, seconds)`, `release(room, after_seconds)` and
`view_from(room or null)` (a second viewpoint's room). Emits `RoomChanged` on itself.
**Directly constructible** as `RoomGraph`. Sources: [Rust implementation](../../../src/engine/ecs/component/room_graph.rs), [system](../../../src/engine/ecs/system/room_system.rs) and [MMS registry](../../../src/scripting/registries/room_registry.rs).

### `MountableComponent`
<!-- catalog:component source="MountableComponent" mms="direct" names="Mountable" -->

`Mountable` declares a single-seat destination with an entry zone, a mounted alignment anchor,
and a dismount anchor. In XR a button of the right hand (`InputSettings.xr.seat_button()`: "b", or
"a") gets in and out, and grips only hold: a walking Rider is offered the free `.on_grip()` seat
they look at among those whose entry zone holds their anchor, and a seated one the way out. That
press is then not a jump, and scripts don't see it. `rider.seat_offer()` is null or a table of
`mountable`, `verb` (`.verb("sit")`, the default), `seated` and `at` (where the seat is); the Rider
gets a `SeatOfferChanged` DataEvent when it changes (`ui/seat_prompt.mms` shows it). A seat with
`.air(1.0)` is offered only to those standing on its vehicle's carry deck. On desktop a grip (the
right mouse button) does both. It mounts only when the pointer-associated Rider's anchor is
inside the entry zone. When several Mountables share one owner, a grip picks the free one whose
entry zone holds the Rider's anchor, so one grip surface can serve a driver, a passenger and a
truck bed. `.auto_mount_zone(zone)` also mounts, without a grip, any unmounted Rider whose movement
root stands in that zone while the seat is free; keep the dismount anchor outside it.
`.shared(id)` names the vehicle it sits on to other peers, so anyone riding that vehicle, in any
seat, is sent relative to it (`MotionProbe.space("carrier")`); the id must be unique.
`.seat(transform)` gives it a place to sit: the rider's avatar sits with its hip joints on that
transform, facing its -Z, legs in a sitting pose and the torso bending to the head (an `AVC` with
`posture("auto")`); without one, or with null, riders stand at the mount anchor. For another
player's copy, `avatar.sit_on(shared_id, seat_name, lift, forward)` does the same by the seat transform's name
at the metres above and ahead of it given last (empty strings stand it up; false while this scene lacks the
seat). `.cushion(zone)` names a `Zone.cube` over the seat, its floor on the cushion: loose Grabbables
in it as someone sits down lift them, at most by the box's height, and taking them away lets them
down. Someone already sitting there lifts them too, into their lap. An enabled
Mountable supplies its owner with a runtime-only raycast marker when one is not already authored.
**Directly constructible** as `Mountable`. Sources: [Rust implementation](../../../src/engine/ecs/component/mountable.rs) and [MMS registry](../../../src/scripting/component_registry.rs).

```mms parse-only
Mountable
    .entry_zone("[name='entry_zone']")
    .mount_anchor("[name='seat']")
    .dismount_anchor("[name='exit']")
    .auto_mount_zone("[name='floor_zone']")
    .on_grip() {}
```

### `ClimbableComponent`
<!-- catalog:component source="ClimbableComponent" mms="direct" names="Climbable" -->

`Climbable`, `Climbable.on()`, and `Climbable.off()` mark a transform's renderable
subtree for XR pointer climbing. An enabled marker automatically makes the owner
raycastable unless it already has a raycast policy. An XR grip (or OpenXR hand
interaction grasp, when provided by the runtime) captures a pointer ray hit.
Climbing acquisition starts 9 cm behind the normal pointer origin along the
same direction, allowing a grip when the fingertip has just passed a rung.
The visible laser and trigger/UI rays retain their original origin. This is
a fixed world-space backoff, rather than a sampled avatar wrist position.
While held, moving the hand shifts the XR locomotion root in the opposite
direction. Static contact constrains that movement. The most recently gripping
hand controls locomotion, and releasing it transfers control to the other hand
without a jump. Grip release restores ordinary gravity. Desktop pointers do not
climb. Ray misses do not fall back to proximity zones.

```mms
T {
    Climbable {}
    R.cylinder(0.03, 1.0, 20) {}
}
```

### `DraggableComponent`
<!-- catalog:component source="DraggableComponent" mms="direct" names="Draggable" -->

`Draggable` and `Draggable.on()` move the marker's owning transform. `Draggable.parent()` moves
the next transform above that owner. `Draggable.target(ref)` instead requires one explicit
transform, where `ref` may be a selector, a live component object, or `@uuid:` GUID. Selectors are
local by default; prefix them with `../` to climb authoring scopes or `/` to search world roots.

Explicit resolution is strict: missing, ambiguous, or non-transform targets do not fall back to
the owner or parent. A live cached target remains sticky, selector targets may bind a replacement
after deletion, and GUID targets never retarget. The resolved target is captured at `DragStart`
and cannot switch before that gesture's `DragEnd`. All target modes chain with
`.plane("object" | "camera")` or two authored world axes.
**Directly constructible** as `Draggable`; canonical serialization writes the owner, parent, or
explicit target constructor before an optional chained plane call. Sources: [Rust implementation](../../../src/engine/ecs/component/draggable.rs) and [MMS registry](../../../src/scripting/component_registry.rs).

```mms parse-only
T { Draggable.plane("camera") {} }
T { Draggable.target("../#panel_root").plane("camera") {} }
```

### `RayCastComponent`
<!-- catalog:component source="RayCastComponent" mms="direct" names="Raycast" -->
Carries ray cast state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Raycast, pointer, and gesture systems; `RayIntersected`, `DragStart`, `DragMove`, `DragEnd`, and `Click` are relevant.
**Directly constructible** as `Raycast`. Sources: [Rust implementation](../../../src/engine/ecs/component/raycast.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Raycast {}
```

### `RaycastableComponent`
<!-- catalog:component source="RaycastableComponent" mms="direct" names="Raycastable" -->
Carries raycastable state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Raycast, pointer, and gesture systems; `RayIntersected`, `DragStart`, `DragMove`, `DragEnd`, and `Click` are relevant.
**Directly constructible** as `Raycastable`. Sources: [Rust implementation](../../../src/engine/ecs/component/raycastable.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Raycastable {}
Raycastable.drag_continuation("captured").drag_mapping("start_ray_plane") {}
```

`raycastable.set_enabled(false)` takes what it governs out of ray picking at runtime (hidden
renderables still take clicks), `set_enabled(true)` puts it back, and `is_enabled()` reads it.

Drag continuation accepts `"auto"`, `"require_target_contact"`, or `"captured"`. Drag mapping
accepts `"auto"`, `"contact_hit"`, or `"start_ray_plane"`. The two policies are independent.
`"auto"` preserves legacy inference: controller `Draggable` targets follow captured controller
translation, ordinary desktop drags use a captured start-ray plane under the default gesture
setting, and ordinary spatial targets require contact and use the current hit point.

### `RaycastableShapeComponent`
<!-- catalog:component source="RaycastableShapeComponent" mms="direct" names="RaycastableShape" -->
Carries raycastable shape state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Raycast, pointer, and gesture systems; `RayIntersected`, `DragStart`, `DragMove`, `DragEnd`, and `Click` are relevant.
**Directly constructible** as `RaycastableShape`. Sources: [Rust implementation](../../../src/engine/ecs/component/raycastable_shape.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
RaycastableShape {}
```

### `SelectableComponent`
<!-- catalog:component source="SelectableComponent" mms="direct" names="Selectable" -->
Carries selectable state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Selection system; `SelectionChanged`, `SelectionAdded`, `SelectionRemoved`, and `SelectionCleared` are relevant.
**Directly constructible** as `Selectable`. Sources: [Rust implementation](../../../src/engine/ecs/component/selectable.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Selectable {}
```

### `SelectionComponent`
<!-- catalog:component source="SelectionComponent" mms="direct" names="Selection" -->
Carries selection state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Selection system; `SelectionChanged`, `SelectionAdded`, `SelectionRemoved`, and `SelectionCleared` are relevant.
**Directly constructible** as `Selection`. Sources: [Rust implementation](../../../src/engine/ecs/component/selection.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Selection {}
```

### `SelectionStyleStateComponent`
<!-- catalog:component source="SelectionStyleStateComponent" mms="engine-only" names="" -->
Internal selection-system state used to restore visual styles after deselection. Use it when a tree needs this state or behavior. Selection system; `SelectionChanged`, `SelectionAdded`, `SelectionRemoved`, and `SelectionCleared` are relevant.
**Engine-only.** Direct MMS construction is unavailable; constructing `Selection` is the closest public way to make the selection system create and use this state. Sources: [Rust implementation](../../../src/engine/ecs/system/selection_system.rs).
```mms parse-only
Selection {}
```

### `ToggleComponent`
<!-- catalog:component source="ToggleComponent" mms="direct" names="Toggle" -->
Carries an independent boolean UI value. Clicking its styled owner flips the value, updates the standard active highlight, and emits `ToggleChanged`; `ToggleSet` synchronizes it programmatically.
**Directly constructible** as `Toggle.on()` or `Toggle.off()`. Sources: [Rust implementation](../../../src/engine/ecs/component/toggle.rs), [toggle system](../../../src/engine/ecs/system/toggle_system.rs), and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Toggle.on()
```

### `SliderComponent`
<!-- catalog:component source="SliderComponent" mms="direct" names="Slider" -->
Carries a finite horizontal numeric range, optional step, current value, and disabled state. `SliderSystem` owns pointer/keyboard interaction and the stable track and thumb mounts; authored component trees may supply the graphics.
**Directly constructible** as `Slider`, including builder calls such as `range`, `step`, `value`, `width`, `track`, and `thumb`. Live methods expose `value()`, `set_value(...)`, silent `sync_value(...)`, `track_mount()`, and `thumb_mount()`. Sources: [Rust implementation](../../../src/engine/ecs/component/slider.rs), [slider system](../../../src/engine/ecs/system/slider_system.rs), and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Slider.range(0.0, 1.0).step(0.1).value(0.5)
```

### `TextInputComponent`
<!-- catalog:component source="TextInputComponent" mms="direct" names="TextInput" -->
Carries text input state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Text-input system; focus/edit intents and `TextInputFocusChanged`/`TextInputChanged` are relevant.
**Directly constructible** as `TextInput`. Sources: [Rust implementation](../../../src/engine/ecs/component/text_input.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TextInput {}
```

### `TextInputGlyphHitComponent`
<!-- catalog:component source="TextInputGlyphHitComponent" mms="engine-only" names="" -->
Internal glyph hit target created by the text-input system for caret placement. Use it when a tree needs this state or behavior. Text-input system; focus/edit intents and `TextInputFocusChanged`/`TextInputChanged` are relevant.
**Engine-only.** Direct MMS construction is unavailable; constructing `TextInput` is the closest public way to make the text-input system create glyph hit targets. Sources: [Rust implementation](../../../src/engine/ecs/component/text_input.rs).
```mms parse-only
TextInput { "editable" }
```

### `PointerLockComponent`
<!-- catalog:component source="PointerLockComponent" mms="direct" names="PointerLock" -->
Asks the desktop window to lock the mouse pointer: hidden, held in the window, raw motion as mouse look and pointing from the window centre. Only a winit window can lock (Android stays unlocked). Escape or losing focus releases it; a left click takes it again. `set_enabled` and `locked()` control and read it.
**Directly constructible** as `PointerLock`. Sources: [Rust implementation](../../../src/engine/ecs/component/pointer_lock.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
PointerLock() {}
```

## Cameras and XR

### `Camera2DComponent`
<!-- catalog:component source="Camera2DComponent" mms="direct" names="Camera2D" -->
Carries camera2 d state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Camera/XR systems; registration intents and XR button/axis events are relevant.
**Directly constructible** as `Camera2D`. Sources: [Rust implementation](../../../src/engine/ecs/component/camera_2d.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Camera2D {}
```

### `CubeCameraComponent`
<!-- catalog:component source="CubeCameraComponent" mms="direct" names="CubeCamera" -->
An environment probe: renders its surroundings into a cube texture when `bake()` is called, from its parent transform's world position with world-aligned faces, then emits `CaptureReady` on itself. A material declares a `cube` input (`import { cube } from "types"`) and is given the probe (`environment = probe`); its shader samples `layout(set = 1, binding = 2) uniform samplerCube`. Faces are named by world direction (`faces("+x -x +y +z -z")`); skipped faces stay black. `exclude(node)` leaves that node's renderable (one, typically the reflecting surface) out of the bake. Faces are stored with z negated: sample `vec3(d.x, d.y, -d.z)` for a world direction `d`.
**Directly constructible** as `CubeCamera`. Sources: [Rust implementation](../../../src/engine/ecs/component/cube_camera.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let probe = CubeCamera.size(256).faces("+x -x +y +z -z").near(0.05).far(60.0)
T.position(0.0, 1.5, 0.0) { probe }
probe.bake()
```

### `Camera3DComponent`
<!-- catalog:component source="Camera3DComponent" mms="direct" names="Camera3D" -->
Carries camera3 d state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Camera/XR systems; registration intents and XR button/axis events are relevant.
**Directly constructible** as `Camera3D`. Sources: [Rust implementation](../../../src/engine/ecs/component/camera_3d.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Camera3D {}
```

A capture target (`capture_target(width, height)`) never becomes the window camera: it renders the scene once into its own texture each time `capture()` is called, then emits `CaptureReady` on itself. Surfaces show the last capture with `Texture.camera(camera)`.
```mms parse-only
let feed = C3D.capture_target(512, 288) { fov(70.0) }
T.position(0.0, 3.0, 4.0) { feed }
R.square() { Texture.camera(feed) }
feed.capture()
```

### `CameraXRComponent`
<!-- catalog:component source="CameraXRComponent" mms="direct" names="CameraXR" -->
Carries camera xr state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Camera/XR systems; registration intents and XR button/axis events are relevant.
**Directly constructible** as `CameraXR`. Sources: [Rust implementation](../../../src/engine/ecs/component/camera_xr.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
CameraXR {}
```

### `ControllerXRComponent`
<!-- catalog:component source="ControllerXRComponent" mms="alias" names="XRHand" -->
Carries controller xr state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Camera/XR systems; registration intents and XR button/axis events are relevant.
**Available through an alias.** Construct this Rust type as `XRHand`; compatibility aliases are `XrHand`, `VRHand`, and `VrHand`. Sources: [Rust implementation](../../../src/engine/ecs/component/controller_xr.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
XRHand(true, "Left", "Aim").laser()
```

`.laser()` adds one runtime-only, noninteractive cyan direction laser along local `-Z`.
Avatar alignment is intentionally separate: author `JointRetargetBasis` beneath the avatar GLTF
and a `RestAttachment` around the pointer content.

### `ViewFollowComponent`
<!-- catalog:component source="ViewFollowComponent" mms="direct" names="ViewFollow" -->
`ViewFollow.source(ref)` places its transform where `ref` is as seen from your eyes. In XR third person the view stands behind your avatar, so a controller model on your tracked hand would show at the avatar; under a ViewFollow it shows where your hand is relative to your head, carried by the same offset as the view. Without a third-person view it sits on the source. Written every frame from the last rendered frame's view.
**Directly constructible** as `ViewFollow`. Sources: [Rust implementation](../../../src/engine/ecs/component/view_follow.rs), [system](../../../src/engine/ecs/system/view_follow_system.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
T { ViewFollow.source("[name='player_left_target']") }
```

### `XrComponent`
<!-- catalog:component source="XrComponent" mms="direct" names="XR" -->
Carries xr state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Camera/XR systems; registration intents and XR button/axis events are relevant.
**Directly constructible** as `XR`. Sources: [Rust implementation](../../../src/engine/ecs/component/xr.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
XR {}
```

### `XREyeTrackingComponent`
<!-- catalog:component source="XREyeTrackingComponent" mms="direct" names="XREyeTracking" -->
Transport-neutral eye-tracking selector. Source components are its direct children; the eye-tracking system creates defaults for priority entries without one and copies the selected normalized samples here for AvatarControl to consume.
**Directly constructible** as `XREyeTracking`. Sources: [Rust implementation](../../../src/engine/ecs/component/xr_eye_tracking.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
XREyeTracking.on() {}
```

### `OpenXREyeTrackingComponent`
<!-- catalog:component source="OpenXREyeTrackingComponent" mms="engine-only" names="" -->
Eye data from the host's OpenXR session, delivered on its `ExternalXrFrame` after the backend adapter normalizes it. Today that is per-eye closure only.
**Engine-only.** Created automatically under `XREyeTracking` for priority `"openxr"`; it reads per-eye closure from the host's own OpenXR session. Sources: [Rust implementation](../../../src/engine/ecs/component/xr_eye_tracking.rs).
```mms parse-only
XREyeTracking.on() {}
```

### `HTCEyeTrackingComponent`
<!-- catalog:component source="HTCEyeTrackingComponent" mms="direct" names="HTCEyeTracking,XREyeTrackingHTC" -->
Eye-tracking source for the bespoke binary UDP receiver (not native HTC tracking). `listen(addr, port)` sets where it listens. `XREyeTrackingHTC` is the older name for the same type.
**Directly constructible** as `HTCEyeTracking`, `XREyeTrackingHTC`. Sources: [Rust implementation](../../../src/engine/ecs/component/xr_eye_tracking.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
XREyeTracking.on() { HTCEyeTracking.on() {} }
```

### `VRChatOSCEyeTrackingComponent`
<!-- catalog:component source="VRChatOSCEyeTrackingComponent" mms="direct" names="VRChatOSCEyeTracking" -->
Eye-tracking source that receives VRChat OSC eye parameters over UDP; `listen(addr, port)` sets where.
**Directly constructible** as `VRChatOSCEyeTracking`. Sources: [Rust implementation](../../../src/engine/ecs/component/xr_eye_tracking.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
XREyeTracking.on() { VRChatOSCEyeTracking.on() {} }
```

### `MediaPipeEyeTrackingComponent`
<!-- catalog:component source="MediaPipeEyeTrackingComponent" mms="direct" names="MediaPipeEyeTracking" -->
Configuration anchor for a future webcam/MediaPipe eye-tracking source, constructible now so source priority and scene layout need no later migration. It produces no samples yet.
**Directly constructible** as `MediaPipeEyeTracking`. Sources: [Rust implementation](../../../src/engine/ecs/component/xr_eye_tracking.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
XREyeTracking.on() { MediaPipeEyeTracking.on() {} }
```

### `HandTrackingComponent`
<!-- catalog:component source="HandTrackingComponent" mms="direct" names="HandTracking" -->
Opts in to XR hand tracking owning the finger rotations of the owning GLTF's humanoid map.
**Directly constructible** as `HandTracking`. Sources: [Rust implementation](../../../src/engine/ecs/component/hand_tracking.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
HandTracking {}
```

## Physics and motion

### `BlastableComponent`
<!-- catalog:component source="BlastableComponent" mms="direct" names="Blastable" -->
Opts a Velocity's body into blasts: the push a damage impact carries with `Damage.at(...).blast(radius, speed, spin)` (rockets use `.blast(6, 9, 8)`). Place it as a child of the Velocity, like Gravity. A blast reaching the Velocity's driven transform adds speed away from the blast, biased upward and scaled by `1 / mass`, and a turn scaled by `spin / mass`: a yaw that swings the front away, or with `.tumble()` a roll across the push. Both fall off to zero at the blast radius. Vehicles get one from `ship_vehicle_motion`.
**Directly constructible** as `Blastable`. Sources: [Rust implementation](../../../src/engine/ecs/component/blastable.rs), [blast system](../../../src/engine/ecs/system/blast_system.rs) and [MMS registry](../../../src/scripting/registries/geometry_registry.rs).
```mms parse-only
Velocity {
    T {}
    Blastable.mass(1.6).spin(0.3) {}
}
```

### `PushableComponent`
<!-- catalog:component source="PushableComponent" mms="direct" names="Pushable" -->
Lets players and vehicles push a Velocity's body along by walking or driving into it. Place it as a child of the Velocity, like Gravity. The body needs `Collidable.static()` zones, which block what pushes, and `Collidable.slide()` zones with the body as their `movement_target`, which keep it out of walls and on the floor. `mass` (at least 1, the default) is how hard it is to get going. Pushes are level and don't turn it. With a `Replicated` under the body, pushing one that's standing still takes it over.
**Directly constructible** as `Pushable`. Sources: [Rust implementation](../../../src/engine/ecs/component/pushable.rs), [contact system](../../../src/engine/ecs/system/static_contact_push.rs) and [MMS registry](../../../src/scripting/registries/geometry_registry.rs).
```mms parse-only
Velocity {
    T { Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() {} } }
    Gravity {}
    Pushable.mass(2.0) {}
}
```

### `GravityComponent`
<!-- catalog:component source="GravityComponent" mms="direct" names="Gravity" -->
Carries gravity state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Gravity engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Gravity`. Sources: [Rust implementation](../../../src/engine/ecs/component/gravity.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Gravity {}
```

### `SecondaryMotionComponent`
<!-- catalog:component source="SecondaryMotionComponent" mms="direct" names="SecondaryMotion" -->
Carries secondary motion state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Secondary Motion engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `SecondaryMotion`. Sources: [Rust implementation](../../../src/engine/ecs/component/secondary_motion.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
SecondaryMotion {}
```

### `JointRetargetBasisComponent`
<!-- catalog:component source="JointRetargetBasisComponent" mms="direct" names="JointRetargetBasis" -->
Declares a canonical two-axis rest basis for one joint in the nearest ancestor GLTF armature. All five references resolve uniquely within that imported armature; runtime matrices and diagnostics are retained by `JointBasisRetargetingSystem`.
**Directly constructible** as `JointRetargetBasis`. Sources: [Rust implementation](../../../src/engine/ecs/component/joint_retarget_basis.rs), [retained runtime](../../../src/engine/ecs/system/joint_basis_retargeting_system.rs), and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
JointRetargetBasis("#hand", "#middle1", "#middle3", "#little1", "#index1")
```

### `HumanoidBoneMapComponent`
<!-- catalog:component source="HumanoidBoneMapComponent" mms="direct" names="HumanoidBoneMap" -->

**Directly constructible** as `HumanoidBoneMap`. It declares GLTF-owned semantic humanoid slots;
Auto is enabled by default, explicit references and absences take precedence, and runtime reports
are retained outside authored serialization.

```mms
HumanoidBoneMap()
  .slot("left_hand", "[name='J_Bip_L_Hand']")
  .absent("neck")
  .automap_disable()
```

### `HandProxyComponent`
<!-- catalog:component source="HandProxyComponent" mms="direct" names="HandProxy" -->
Names what drives an avatar hand target. Put it under the Transform an AVC names with
`left_hand_target(...)` / `right_hand_target(...)`; its source is that hand's `XRHand`, which
supplies pose validity, the hand basis correction, the laser and the grip attachment. Mode today:
tracked, the target stays on the source's tracked transform (AVC places it there when it binds the
arm) and the arm follows tracking. Untracked (desktop, NPCs), `HandPoseDriverSimulationSystem`
moves it: the arm keeps its animated pose at rest and reaches toward what `.pointer(ref)` holds or
points at nearby, easing in and out. While tracked but out of the arm's reach it reports
`HandProxySeparated:<target name>` and `HandProxyJoined:<target name>` DataEvents (for controller
ghosts). `simulated_pose()` is where an untracked hand reaches or holds, as its tracked transform's
local pose (null at rest or tracked), for sending to peers like a tracked hand. `.ease_tracking(true)`
eases the arm on and off its source as it becomes valid and invalid (a peer's hands). See [hand pose driver simulation](../../task/hand-pose-driver-simulation.md).
**Directly constructible** as `HandProxy`. Sources: [Rust implementation](../../../src/engine/ecs/component/hand_proxy.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
T { name = "right_hand_target" HandProxy.right("[name='right_xr_hand']").pointer("[name='desktop_pointer']") }
```

### `RestAttachmentComponent`
<!-- catalog:component source="RestAttachmentComponent" mms="direct" names="RestAttachment" -->
Declares an imported target's immutable rest transform relative to an imported anchor. Resolution
is scoped to the owning GLTF supplied by the consumer and is independent from basis correction.
**Directly constructible** as `RestAttachment`. Sources: [Rust implementation](../../../src/engine/ecs/component/rest_attachment.rs), [runtime resolution](../../../src/engine/ecs/system/rest_attachment.rs), and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
RestAttachment("#hand", "#middle3")
```

### `SpringBoneComponent`
<!-- catalog:component source="SpringBoneComponent" mms="direct" names="SpringBone" -->
Carries spring bone state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Directly constructible** as `SpringBone`. Sources: [Rust implementation](../../../src/engine/ecs/component/secondary_motion.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
SpringBone.from_root("[name='tail']").virtual_end_length_ratio(1.0)
```

### `SpringCollidersComponent`
<!-- catalog:component source="SpringCollidersComponent" mms="direct" names="SpringColliders" -->
Groups explicitly authored spring collider configurations within a glTF instance.
**Directly constructible** as `SpringColliders`. Sources: [Rust implementation](../../../src/engine/ecs/component/secondary_motion.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
SpringColliders {}
```

### `SpringColliderComponent`
<!-- catalog:component source="SpringColliderComponent" mms="direct" names="SpringCollider" -->
Defines one or more spherical secondary-motion colliders at explicit glTF node targets. A
target may also be a live `T` a script attached under a joint, such as a point halfway down a thigh.
Spheres push only the joints and ends of a chain, not the lengths between, and do so after its
`max_swing`.
**Directly constructible** as `SpringCollider`. Sources: [Rust implementation](../../../src/engine/ecs/component/secondary_motion.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
SpringCollider.sphere("[name='J_Bip_C_Hips']", 0.11)
```

### `SpringJointComponent`
<!-- catalog:component source="SpringJointComponent" mms="direct" names="SpringJoint" -->
Carries spring joint state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Spring Joint engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `SpringJoint`. Sources: [Rust implementation](../../../src/engine/ecs/component/secondary_motion.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
SpringJoint {}
```

### `PathComponent`
<!-- catalog:component source="PathComponent" mms="direct" names="Path" -->
One centreline in its nearest transform's coordinates, resampled every `spacing` metres of arc length: authored as `points` (`[x, y, z]` or `[x, y, z, roll]`) or `segments` (`{ straight = m }`, `{ arc = radius angle = a }` from `start(position, heading)`). Scripts sample it (`length()`, `frame(s)`, `frame_at_t(t)`, `sample(i)`, `sample_count()`, `frames(from, to, every)`, `closest(point)`; frames are `[position, quaternion]`) to build along it, and the editor's "show paths" draws it. See [paths and PathConstraint](../../task/path-and-path-constraint.md). Not `PathGraph`.
**Directly constructible** as `Path`. Sources: [Rust implementation](../../../src/engine/ecs/component/path.rs) and [MMS registry](../../../src/scripting/registries/path_registry.rs).
```mms parse-only
Path.spacing(0.5) { points([[0.0, 0.0, 0.0], [0.0, 0.0, 10.0]]) }
```

### `PathConstraintComponent`
<!-- catalog:component source="PathConstraintComponent" mms="direct" names="PathConstraint" -->
Keeps its nearest transform on a `Path` (a train car on its track): one degree of freedom, its distance `s` along the path, moved each physics step before the carry by its command (`go_to(s)`: accelerate to `max_speed` and brake to stop on it; `run(speed)`: a throttle; `hold()`), and placed so its contacts (`contacts([z, ...])`: offsets along its +Z, such as a car's bogie centres) lie on the path, or at the path's frame without any. `follow(lead, offset)` keeps a fixed distance from a lead constraint. Read `s()`, `speed()`, `arrived()`; `set_s` and `set_speed` correct it (multiplayer). See [paths and PathConstraint](../../task/path-and-path-constraint.md).
**Directly constructible** as `PathConstraint`. Sources: [Rust implementation](../../../src/engine/ecs/component/path_constraint.rs) and [MMS registry](../../../src/scripting/registries/path_constraint_registry.rs).
```mms parse-only
PathConstraint.path("#line_track").at(12.0).max_speed(20.8).accel(0.9).brake(1.35).contacts([-5.0, 5.0]) {}
```

### `PathGraphComponent`
<!-- catalog:component source="PathGraphComponent" mms="direct" names="PathGraph" -->
A ground-plane waypoint graph for walking routes. `PathGraph({ nodes, obstacles, bounds })` takes `[x, y, z]` waypoints, padded `[min_x, max_x, min_z, max_z]` obstacle rectangles and a walkable rectangle, and builds its edges once. Methods: `route(here, goal)` returns `{ points, length }` or null; `nearest(here, goals)` takes points or `{ point, cost }` tables and returns `{ index, points, length }` for the cheapest goal to walk to, or null. See [path finding system](../../spec/path-finding-system.md).
**Directly constructible** as `PathGraph`. Sources: [Rust implementation](../../../src/engine/ecs/component/path_graph.rs), [search](../../../src/engine/ecs/system/path_finding_system.rs) and [MMS API](../../../src/scripting/path_graph_api.rs).
```mms parse-only
PathGraph({ nodes = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] obstacles = [[1.0, 2.0, -1.0, 1.0]] bounds = [-5.0, 5.0, -5.0, 5.0] }) {}
```

### `AccelerationComponent`
<!-- catalog:component source="AccelerationComponent" mms="direct" names="Acceleration" -->
A native motion provider for the Velocity it sits under: a constant local or world acceleration up to `max_speed`, or `drive()` for wheeled vehicles (throttle, steering, braking and per-wheel spin).
**Directly constructible** as `Acceleration`. Sources: [Rust implementation](../../../src/engine/ecs/component/rocket_motion.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Acceleration.local([0.0, 0.0, -4.0]).max_speed(12.0) {}
```

### `SpringComponent`
<!-- catalog:component source="SpringComponent" mms="direct" names="Spring" -->
A wheel on a spring, holding up the body a Velocity moves. `ground(radius)` goes under a Transform on that body, at the wheel's centre at rest: `radius` above level ground. The wheel follows the ground; all of a body's springs share its weight and make it bounce, pitch and roll. `travel(rise, drop)` is how far the wheel moves from rest (metres, default 0.20 and 0.12), `bounce(frequency, damping)` how the body rides (bounces a second and 0 to 1, default 1.6 and 0.4; lower is softer). `draw(wheel, coil, length)` has it move a wheel's Transform and squeeze a coil's. It works while the body has gravity, on `Collidable.static()` surfaces outside collision contexts; keep the body's own `slide()` zones above the wheels' reach, as its belly.
**Directly constructible** as `Spring`. Sources: [Rust implementation](../../../src/engine/ecs/component/spring.rs), [system](../../../src/engine/ecs/system/spring_system.rs) and [MMS registry](../../../src/scripting/registries/ground_spring_registry.rs).
```mms parse-only
T.position(0.7, 0.3, -0.6) { Spring.ground(0.3).travel(0.2, 0.12).bounce(1.6, 0.4) {} }
```

### `ProjectileImpactComponent`
<!-- catalog:component source="ProjectileImpactComponent" mms="direct" names="ProjectileImpact" -->
Opts a moving zone into projectile impact observation: when it hits another zone, `ProjectileHit` is emitted with both zones, the point and the normal.
**Directly constructible** as `ProjectileImpact`. Sources: [Rust implementation](../../../src/engine/ecs/component/rocket_motion.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Zone.sphere(0.2) { Collidable.sensor() {} ProjectileImpact {} }
```

### `ZoneComponent`
<!-- catalog:component source="ZoneComponent" mms="direct" names="Zone" -->
An invisible region (cube, sphere or capsule) shared by interaction, collision and solver consumers. A bare zone has no physical response; sibling and child components decide what it means. `enable_events()` turns on `ZoneEntered`/`ZoneExited`.
**Directly constructible** as `Zone`. Sources: [Rust implementation](../../../src/engine/ecs/component/zone.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Zone.cube([0.5, 0.5, 0.5]) {}
```

### `CollidableComponent`
<!-- catalog:component source="CollidableComponent" mms="direct" names="Collidable" -->
Opts its parent zone into collision: `static()` geometry (with `friction`, `support_only`, `movement_only`), a `slide()` collider that constrains a pose another system supplies, or a `sensor()` that only reports overlap. `hit_only()` leaves it to shots and zone sweeps: nothing is moved or blocked by it.
**Directly constructible** as `Collidable`. Sources: [Rust implementation](../../../src/engine/ecs/component/collidable.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
```

### `CollisionContextComponent`
<!-- catalog:component source="CollisionContextComponent" mms="direct" names="CollisionContext" -->
A local collision space for the zones beneath it, kept in its nearest transform's coordinates (usually a vehicle body). Its zones are a separate local tree, so moving the vehicle never refits them, and only movers whose context is this one collide with them; `passthrough` lets those movers also collide with the world. `step_barrier(true)` (train cars) updates what's inside once a frame, after the physics steps, instead of on every step; what the steps move themselves still updates each step.
**Directly constructible** as `CollisionContext`. Sources: [Rust implementation](../../../src/engine/ecs/component/collision_context.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
CollisionContext {}
```

### `RaycastContextComponent`
<!-- catalog:component source="RaycastContextComponent" mms="direct" names="RaycastContext" -->
A local raycast space for the raycastable renderables and zones beneath it, kept in its nearest transform's coordinates (usually a vehicle body). Its targets are a separate local tree, so moving the vehicle never refits them in the world raycast index. A ray searches it only when it starts inside `reach_zone` (tested in the vehicle's frame); without one, every ray does. Keep what must be hit from far away (a shootable exterior) outside it.
**Directly constructible** as `RaycastContext`. Sources: [Rust implementation](../../../src/engine/ecs/component/raycast_context.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
RaycastContext {}
```

### `IntegrityComponent`
<!-- catalog:component source="IntegrityComponent" mms="direct" names="Integrity" -->
How intact a part is, by damage received. Damage reaching within `reach` lowers it; each named `threshold` emits one `DataEvent` the first time integrity falls to it, and `repair` restores it. What a threshold means is up to the scene.
**Directly constructible** as `Integrity`. Sources: [Rust implementation](../../../src/engine/ecs/component/integrity.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Integrity.max(10.0).reach(3.0).threshold("broken", 0.0) {}
```

### `DestroyableComponent`
<!-- catalog:component source="DestroyableComponent" mms="direct" names="Destroyable" -->
Opts cube/box pairs, section pieces, or a parent imported rigid renderable into runtime destruction by `Damage` impacts (`threshold`, `cell_size`, `chunk_size`, `remove_below`). Damage state is per instance and never serialized.
**Directly constructible** as `Destroyable`. Sources: [Rust implementation](../../../src/engine/ecs/component/destroyable.rs), [MMS geometry registry](../../../src/scripting/registries/geometry_registry.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Destroyable.threshold(3.0).cell_size(0.25) {}
```

### `DamageComponent`
<!-- catalog:component source="DamageComponent" mms="direct" names="Damage" -->
A damage impact: a sphere at a world position with an amount, optionally carrying a `blast` push, a shallow `dent`, or a ragdoll push. `Damage.at(x, y, z, radius, amount)` is required.
**Directly constructible** as `Damage`. Sources: [Rust implementation](../../../src/engine/ecs/component/destroyable.rs), [MMS geometry registry](../../../src/scripting/registries/geometry_registry.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Damage.at(0.0, 1.0, 0.0, 0.3, 1.0) {}
```

### `CutGeometryComponent`
<!-- catalog:component source="CutGeometryComponent" mms="engine-only" names="" -->
Runtime precise geometry shared by a destroyed renderable and its zone.
**Engine-only.** Created by destruction to hold the precise cut geometry a renderable and its zone share. Sources: [Rust implementation](../../../src/engine/ecs/component/destroyable.rs).
```mms parse-only
Destroyable.threshold(3.0) {}
```

### `DestroyedSourceComponent`
<!-- catalog:component source="DestroyedSourceComponent" mms="engine-only" names="" -->
Marks an authored zone replaced by destruction pieces without changing its authored enabled state.
**Engine-only.** Created by destruction to suppress an original zone while keeping its authored enabled state. Sources: [Rust implementation](../../../src/engine/ecs/component/destroyable.rs).
```mms parse-only
Destroyable.threshold(3.0) {}
```

### `DestructionCellComponent`
<!-- catalog:component source="DestructionCellComponent" mms="engine-only" names="" -->
Identifies derived destruction grid frames so retained CombineMesh batches only bake authored sources.
**Engine-only.** Created by destruction for each derived grid frame. Sources: [Rust implementation](../../../src/engine/ecs/component/destroyable.rs).
```mms parse-only
Destroyable.threshold(3.0) {}
```

### `RagdollComponent`
<!-- catalog:component source="RagdollComponent" mms="direct" names="Ragdoll" -->
A passive particle ragdoll for the humanoid avatar it is attached under. Attach it under a paused AvatarControl: it seeds from the current pose, simulates for at most `max_seconds` and writes the skeleton. Removing it puts the bones back. Hands can hold it: `grab(part, anchor)` pulls a body point (`"hips"`, `"chest"`, `"head"`, `"left_hand"`, `"right_foot"`, …) toward a transform's world position until `release(anchor)`; `grab_count()` says how many hold it. A held body never freezes.
**Directly constructible** as `Ragdoll`. Sources: [Rust implementation](../../../src/engine/ecs/component/ragdoll.rs), [docs/draft/particle-ragdolls.md](../../draft/particle-ragdolls.md) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Ragdoll {}
```

### `ReturnToRestWhenStillComponent`
<!-- catalog:component source="ReturnToRestWhenStillComponent" mms="direct" names="ReturnToRestWhenStill" -->
Settles its parent secondary-motion simulation at the imported rest pose once the anchor moves slower than `motion_threshold` (m/s; angular speed counts at a 10 cm radius).
**Directly constructible** as `ReturnToRestWhenStill`. Sources: [Rust implementation](../../../src/engine/ecs/component/return_to_rest_when_still.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
SecondaryMotion { ReturnToRestWhenStill {} }
```

## Layout, text, and HTML

### `HtmlElementComponent`
<!-- catalog:component source="HtmlElementComponent" mms="direct" names="HtmlElement" -->
Carries html element state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Html Element engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `HtmlElement`. Sources: [Rust implementation](../../../src/engine/ecs/component/html_element.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
HtmlElement {}
```

### `InspectLayoutComponent`
<!-- catalog:component source="InspectLayoutComponent" mms="direct" names="InspectLayout" -->
Carries inspect layout state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Layout/scrolling systems; layout registration, `LayoutRootSizeAvailable`, drag, and `Scrolling` signals are relevant.
**Directly constructible** as `InspectLayout`. Sources: [Rust implementation](../../../src/engine/ecs/component/inspect_layout.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
InspectLayout {}
```

### `LayoutBoundsComponent`
<!-- catalog:component source="LayoutBoundsComponent" mms="direct" names="LayoutBounds" -->
Carries layout bounds state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Layout/scrolling systems; layout registration, `LayoutRootSizeAvailable`, drag, and `Scrolling` signals are relevant.
**Directly constructible** as `LayoutBounds`. Sources: [Rust implementation](../../../src/engine/ecs/component/layout_bounds.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
LayoutBounds {}
```

### `LayoutComponent`
<!-- catalog:component source="LayoutComponent" mms="direct" names="LayoutRoot" -->
Marks a subtree as a layout root and supplies its available dimensions to the layout system. Use it when a tree needs this state or behavior. Layout/scrolling systems; layout registration, `LayoutRootSizeAvailable`, drag, and `Scrolling` signals are relevant.
**Directly constructible** as `LayoutRoot`. Sources: [Rust implementation](../../../src/engine/ecs/component/layout.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
LayoutRoot {}
```

### `ScrollingComponent`
<!-- catalog:component source="ScrollingComponent" mms="direct" names="Scrolling" -->
Carries scrolling state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Layout/scrolling systems; layout registration, `LayoutRootSizeAvailable`, drag, and `Scrolling` signals are relevant.
**Directly constructible** as `Scrolling`. Sources: [Rust implementation](../../../src/engine/ecs/component/scrolling.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Scrolling {}
```

### `StyleComponent`
<!-- catalog:component source="StyleComponent" mms="direct" names="Style" -->
Carries style state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Layout/scrolling systems; layout registration, `LayoutRootSizeAvailable`, drag, and `Scrolling` signals are relevant.
**Directly constructible** as `Style`. Sources: [Rust implementation](../../../src/engine/ecs/component/style.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Style {}
```

### `TextComponent`
<!-- catalog:component source="TextComponent" mms="direct" names="Text" -->
Carries text state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Text engine subsystem; its component lifecycle is processed at signal drain points.
A text draws as one mesh of its glyphs, shared by every text with the same content (each its own instance, so equal labels batch); `separate_glyphs(true)` (constructor or builder) makes one renderable per glyph instead, for text handled a glyph at a time. Text inputs always use separate glyphs.
**Directly constructible** as `Text`. Sources: [Rust implementation](../../../src/engine/ecs/component/text.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Text {}
```

### `TextShadowComponent`
<!-- catalog:component source="TextShadowComponent" mms="direct" names="TextShadow" -->
**Deprecated**: to be removed; don't use it in new content. Carries text shadow state used when that engine feature is present in a component tree. The Text Shadow engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `TextShadow`. Sources: [Rust implementation](../../../src/engine/ecs/component/text_shadow.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TextShadow {}
```

### `LayoutVisualPlacementComponent`
<!-- catalog:component source="LayoutVisualPlacementComponent" mms="engine-only" names="" -->
Runtime correction, in the visual transform's parent space, that places an authored visual inside its owning layout item's content box. Source bounds exclude it, so repeated layout passes don't feed it back into measurement.
**Engine-only.** Created by layout to place an authored visual inside its layout item's content box. Sources: [Rust implementation](../../../src/engine/ecs/component/layout_visual_placement.rs).
```mms parse-only
Transform {}
```

## Audio and music

### `AudioBandPassFilterComponent`
<!-- catalog:component source="AudioBandPassFilterComponent" mms="direct" names="AudioBandPassFilter" -->
Carries audio band pass filter state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Directly constructible** as `AudioBandPassFilter`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_band_pass_filter.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AudioBandPassFilter(1000.0, 2.0, 0.7) {}
```

### `AudioBufferSizeComponent`
<!-- catalog:component source="AudioBufferSizeComponent" mms="engine-only" names="" -->
Carries audio buffer size state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Engine-only.** Direct MMS construction is unavailable; `AudioOutput` is the closest public audio-graph component. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_buffer_size.rs).
```mms parse-only
AudioOutput {}
```

### `AudioClipComponent`
<!-- catalog:component source="AudioClipComponent" mms="direct" names="AudioClip" -->
Carries audio clip state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Directly constructible** as `AudioClip`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_clip.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AudioClip {}
```

### `AudioGainComponent`
<!-- catalog:component source="AudioGainComponent" mms="direct" names="AudioGain" -->
Carries audio gain state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Directly constructible** as `AudioGain`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_gain.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AudioGain(0.35) {}
```

### `AudioHighPassFilterComponent`
<!-- catalog:component source="AudioHighPassFilterComponent" mms="engine-only" names="" -->
Carries audio high pass filter state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Engine-only.** Direct MMS construction is unavailable; `AudioOutput` is the closest public audio-graph component. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_high_pass_filter.rs).
```mms parse-only
AudioOutput {}
```

### `AudioLimiterComponent`
<!-- catalog:component source="AudioLimiterComponent" mms="direct" names="AudioLimiter" -->
Carries audio limiter state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Directly constructible** as `AudioLimiter`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_limiter.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AudioLimiter(5.0, 80.0, 0.85) {}
```

### `AudioLowPassFilterComponent`
<!-- catalog:component source="AudioLowPassFilterComponent" mms="engine-only" names="" -->
Carries audio low pass filter state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Engine-only.** Direct MMS construction is unavailable; `AudioOutput` is the closest public audio-graph component. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_low_pass_filter.rs).
```mms parse-only
AudioOutput {}
```

### `AudioMixComponent`
<!-- catalog:component source="AudioMixComponent" mms="engine-only" names="" -->
Carries audio mix state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Engine-only.** Direct MMS construction is unavailable; `AudioOutput` is the closest public audio-graph component. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_mix.rs).
```mms parse-only
AudioOutput {}
```

### `AudioObserverComponent`
<!-- catalog:component source="AudioObserverComponent" mms="direct" names="AudioObserver" -->
The ears for spatial audio. Put one on the local player's rig, usually the head target; it takes its position and facing from its nearest transform. While an enabled observer exists, each `AudioOutput` is heard from its own position with distance falloff and left/right panning; without one, audio plays flat. `AudioObserver.off()` disables it. See [spatial audio](../../spec/spatial-audio.md).
**Directly constructible** as `AudioObserver`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_observer.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
T { name = "local_head_target" AudioObserver {} }
```

### `AudioOscillatorComponent`
<!-- catalog:component source="AudioOscillatorComponent" mms="direct" names="AudioOscillator" -->
Carries audio oscillator state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Directly constructible** as `AudioOscillator`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_oscillator.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AudioOscillator {}
```

### `AudioOutputComponent`
<!-- catalog:component source="AudioOutputComponent" mms="direct" names="AudioOutput" -->
Carries audio output state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
With an `AudioObserver` in the scene, an output is spatial by default: heard from its nearest transform, at full volume within 1 m and silent past 40 m. `.range(min, max)` changes those distances; `AudioOutput.flat()` plays centred at full volume (HUD and UI sounds, music).
**Directly constructible** as `AudioOutput`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_output.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AudioOutput {}
AudioOutput.range(1.0, 80.0) {}
AudioOutput.flat() {}
```

### `AudioStreamComponent`
<!-- catalog:component source="AudioStreamComponent" mms="direct" names="AudioStream" -->
A continuous PCM source under an `AudioOutput`, a peer of `AudioClip` and `AudioOscillator`: something outside the scene (a voice worker) pushes audio into it, and it plays through the output's effects and spatial gains, silent while nothing arrives. `AudioStream.voice(peer_id)` plays a session peer's voice chat (see `VoiceChat`); `AudioStream.voice_loopback(input)` plays your own microphone after an Opus encode and decode, a headphone test of the voice path (desktop builds). See [streaming PCM](../../spec/audio-sources.md#51-streaming-pcm-proposed) and [PC VR voice chat](../../task/voice-chat-system.md).
**Directly constructible** as `AudioStream`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_stream.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let microphone = AudioInput {}
AudioOutput.flat() { AudioStream.voice_loopback(microphone) }
```

### `VoiceChatComponent`
<!-- catalog:component source="VoiceChatComponent" mms="direct" names="VoiceChat" -->
Voice chat over the scene's `MultiplayerSession` (desktop builds): `VoiceChat.from(input)` sends an `AudioInput` to the session's peers on its own UDP socket (host 7015, client 7016; `.ports(host, client)` changes them), and peers' voices play through `AudioStream.voice(peer_id)` sources, usually one under an `AudioOutput` on each remote player. `.mode("voice_activation")` (default: sends while the level is over `.threshold(0.02)`, closing at 60% of it), `"push_to_talk"` (while `set_talking(true)`) or `"open"`; `.release_ms(300)` keeps sending after speech or the key stops; `.muted(true)` or `set_muted` overrides every mode. `level()` is the latest 20 ms microphone level, for tuning the threshold, and `transmitting()` says whether it is being sent. Nothing runs until a peer joins. See [PC VR voice chat](../../task/voice-chat-system.md) and [multiplayer](../multiplayer.md#voice-chat).
**Directly constructible** as `VoiceChat`. Sources: [Rust implementation](../../../src/engine/ecs/component/voice_chat.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let microphone = AudioInput {}
let voice = VoiceChat.from(microphone) { threshold(0.03) }
voice
on_global("KeyUp", fn(event) { if event.code == "KeyM" { voice.set_muted(!voice.is_muted()) } })
```

### `ClockComponent`
<!-- catalog:component source="ClockComponent" mms="direct" names="Clock" -->
Carries clock state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Directly constructible** as `Clock`. Sources: [Rust implementation](../../../src/engine/ecs/component/clock.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Clock {}
```

### `MusicNoteComponent`
<!-- catalog:component source="MusicNoteComponent" mms="direct" names="MusicNote" -->
Carries music note state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Audio and clock systems; audio graph, scheduling, playback, and clock registration intents are relevant.
**Directly constructible** as `MusicNote`. Sources: [Rust implementation](../../../src/engine/ecs/component/music_note.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
MusicNote.a(4, 1)
```

### `AudioInputComponent`
<!-- catalog:component source="AudioInputComponent" mms="direct" names="AudioInput" -->
A microphone capture request: which input device, and whether capture is enabled. Capture streams belong to the audio-input runtime, not the component. `Amplitude.from(...)`, `VoiceChat.from(...)` and `AudioStream.voice_loopback(...)` read from it.
**Directly constructible** as `AudioInput`. Sources: [Rust implementation](../../../src/engine/ecs/component/audio_input.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AudioInput {}
```

### `HapticActuatorComponent`
<!-- catalog:component source="HapticActuatorComponent" mms="direct" names="HapticActuator" -->
A reference to one haptic motor, such as a VR controller's. `HapticActuator.devices()` lists them as `{ index, id, name, provider, connected, hand? }`; `HapticActuator {}` is number 0, `.device_number(index)` another for this session, and `.device(id)` one to keep in settings. `vibrate({ seconds, strength, frequency })` replaces the component's last vibration (without `seconds` it lasts until `stop()`; strength is 0 to 1, frequency in Hz is a hint), and `vibrate()` is a short buzz. Several components can share a motor: the strongest plays. With no such device the calls do nothing, and removing the component stops it. `assets/components/haptics.mms` finds a hand's.
**Directly constructible** as `HapticActuator`. Sources: [Rust implementation](../../../src/engine/ecs/component/haptic_actuator.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let actuator = HapticActuator.device("openxr:right") {}
actuator.vibrate({ seconds = 0.03 strength = 0.8 })
```

### `AmplitudeComponent`
<!-- catalog:component source="AmplitudeComponent" mms="direct" names="Amplitude" -->
A rolling RMS level of an audio source such as an `AudioInput`, with an optional high-pass. Only the reference and window are saved; measurement state is runtime only.
**Directly constructible** as `Amplitude`. Sources: [Rust implementation](../../../src/engine/ecs/component/amplitude.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Amplitude.rolling_window(0.080).highpass(120.0) {}
```

### `VolumeNormalizationComponent`
<!-- catalog:component source="VolumeNormalizationComponent" mms="direct" names="VolumeNormalization" -->
Adaptive gain applied to an upstream `Amplitude` reading for analysis (lip sync, meters). It is never an audible audio-graph gain node. `VolumeNormalization.from(amplitude)` is required.
**Directly constructible** as `VolumeNormalization`. Sources: [Rust implementation](../../../src/engine/ecs/component/volume_normalization.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
VolumeNormalization {}
```

## Signals, data, networking, and lifecycle

### `AssetPayloadComponent`
<!-- catalog:component source="AssetPayloadComponent" mms="direct" names="AssetPayload" -->
Carries asset payload state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Asset Payload engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `AssetPayload`. Sources: [Rust implementation](../../../src/engine/ecs/component/asset_payload.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AssetPayload {}
```

### `DataComponent`
<!-- catalog:component source="DataComponent" mms="direct" names="Data" -->
Carries data state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Data engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Data`. Sources: [Rust implementation](../../../src/engine/ecs/component/data.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Data {}
```

### `HttpClientComponent`
<!-- catalog:component source="HttpClientComponent" mms="direct" names="HttpClient" -->
Carries http client state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. HTTP client/server systems; request/reply intents and `HttpRequest`, `HttpResponse`, and `HttpError` are relevant.
**Directly constructible** as `HttpClient`. Sources: [Rust implementation](../../../src/engine/ecs/component/http_client.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
HttpClient {}
```

### `HttpServerComponent`
<!-- catalog:component source="HttpServerComponent" mms="direct" names="HttpServer" -->
Carries http server state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. HTTP client/server systems; request/reply intents and `HttpRequest`, `HttpResponse`, and `HttpError` are relevant.
**Directly constructible** as `HttpServer`. Sources: [Rust implementation](../../../src/engine/ecs/component/http_server.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
HttpServer {}
```

### `MultiplayerSessionComponent`
<!-- catalog:component source="MultiplayerSessionComponent" mms="direct" names="MultiplayerSession" -->
One multiplayer endpoint per process. `MultiplayerSession.host(addr?)` binds and owns the session roster; `MultiplayerSession.join(host_addr)` connects as a client; `MultiplayerSession.from_env()` reads `MITTENS_MULTIPLAYER_ROLE`, `MITTENS_MULTIPLAYER_ADDR`, and `MITTENS_MULTIPLAYER_NAME`. Builders: `player_name`, `tick_hz`, `enabled`. Methods: `send(name, text)`, `is_host()`, `peer_id()`, `local_name()`. Emits `MultiplayerConnected`, `MultiplayerPeerJoined`, `MultiplayerPeerLeft`, `MultiplayerMessage`, and `MultiplayerError`. See [multiplayer](../multiplayer.md).
**Directly constructible** as `MultiplayerSession`. Sources: [Rust implementation](../../../src/engine/ecs/component/multiplayer_session.rs) and [MMS registry](../../../src/scripting/registries/multiplayer_registry.rs).
```mms parse-only
MultiplayerSession.host("0.0.0.0:7010").player_name("rei") {}
```

### `MotionBlendComponent`
<!-- catalog:component source="MotionBlendComponent" mms="direct" names="MotionBlend" -->
Smooths a replicated object on the receiving side: attach it directly under the transform it drives and send network updates to it, never to the transform. Each `correct({ translation, rotation_quat_xyzw, linear?, acceleration?, angular? })` aims at where the sender's object will be after `over` seconds (`p + v·T + ½·a·T²`) and steers there over that time; missing motion is estimated from the previous correction. With `carrier: "id"` in the table, the pose and motion are relative to the vehicle a `Mountable.shared("id")` names, and the object is shown in place on it wherever it is that frame; corrections for a vehicle this scene lacks are dropped. Errors past `snap` metres jump; with no correction for `settle` seconds it eases to a stop. Builders: `over` (default 0.075), `snap` (2), `settle` (0.15), `space` (`"world"` or `"local"` to the target's parent), `enabled`. Methods: `correct(table)`, `snap_to(table)` (deliberate jumps), `set_enabled(bool)` (hand the transform back to local code), `error()` (metres between the shown pose and the last correction when it arrived). Another writer on its transform is reported once and overwritten. Run by `MultiplayerBlendingSystem`; see [motion blending](../../task/multiplayer-motion-blending.md).
**Directly constructible** as `MotionBlend`. Sources: [Rust implementation](../../../src/engine/ecs/component/motion_blend.rs), [system](../../../src/engine/ecs/system/multiplayer_blending_system.rs) and [MMS registry](../../../src/scripting/registries/motion_blend_registry.rs).
```mms parse-only
T { MotionBlend.over(0.075).snap(2.0).settle(0.15) {} }
```

### `MotionProbeComponent`
<!-- catalog:component source="MotionProbeComponent" mms="direct" names="MotionProbe" -->
Measures the motion of the transform it sits under, on the sending side: each frame (after physics, before poses are sent) it differences that transform against the last frame and keeps a smoothed linear velocity, acceleration and angular velocity, for things moved by setting their transform rather than by `Velocity`. Builder: `space` (`"world"`, `"local"`, or `"carrier"`: relative to the vehicle with a shared id that the transform rides, the world while there is none). Methods: `linear()`, `acceleration()`, `angular()` (arrays of three), `pose()` (the translation and rotation last measured, in that space; null before the first frame) `carrier()` (the vehicle's shared id, or `""`), `seat()` (the name of the `Mountable.seat` transform sat on there, or `""`) `seat_lift()` (metres above it, on something that was on the seat) and `seat_forward()` (metres ahead of it, in someone's lap). See [motion blending](../../task/multiplayer-motion-blending.md).
**Directly constructible** as `MotionProbe`. Sources: [Rust implementation](../../../src/engine/ecs/component/motion_blend.rs) and [MMS registry](../../../src/scripting/registries/motion_blend_registry.rs).
```mms parse-only
T { MotionProbe.space("world") {} }
```

### `ReplicationScopeComponent`
<!-- catalog:component source="ReplicationScopeComponent" mms="direct" names="ReplicationScope" -->
The part of a scene whose `Replicated` objects are shared with the other players in the `MultiplayerSession`. Wrap it around them once, near the top; without a session it does nothing. Method: `objects()` (an array of `{ id, target }`). Its events: `ReplicatedAdded`, `ReplicatedRemoved`, `ReplicatedMatched`, `ReplicatedUnknown` and `ReplicatedOwnerChanged`. Run by `ReplicationSystem`; see [sharing objects](../multiplayer.md#share-objects).
**Directly constructible** as `ReplicationScope`. Sources: [Rust implementation](../../../src/engine/ecs/component/replicated.rs), [system](../../../src/engine/ecs/system/replication_system.rs) and [MMS registry](../../../src/scripting/registries/replicated_registry.rs).
```mms parse-only
ReplicationScope { T { Replicated.id("book") {} Grabbable {} } }
```

### `ReplicatedComponent`
<!-- catalog:component source="ReplicatedComponent" mms="direct" names="Replicated" -->
Shares the transform it sits directly under with the other players: whoever grabs it owns it, everyone else sees it move. `Replicated.id("book")` names it, the same on every machine and unique in the session; without a `ReplicationScope` above it does nothing. Builders: `physics("engine" | "script")` (by default the engine turns the object's `Velocity` off while another machine moves it; `"script"` leaves it to a `ReplicatedOwnerChanged` handler), `enabled`, `claimable`. Methods: `claim()` (take it over without grabbing), `is_mine()`, `owner()` (a peer id, or null while it isn't shared with anyone), `set_enabled(bool)` (stop sending and following it on this machine), `set_claimable(bool)` (while this machine owns it, keep others from taking it). Run by `ReplicationSystem`; see [sharing objects](../multiplayer.md#share-objects).
**Directly constructible** as `Replicated`. Sources: [Rust implementation](../../../src/engine/ecs/component/replicated.rs), [system](../../../src/engine/ecs/system/replication_system.rs) and [MMS registry](../../../src/scripting/registries/replicated_registry.rs).
```mms parse-only
T { Replicated.id("book") {} }
```

### `ActorComponent`
<!-- catalog:component source="ActorComponent" mms="direct" names="Actor,Player,Agent" -->
A participant in the scene and its roster entry. `Player.local()` is a person at this machine, `Agent.script()` is driven by script on this machine, and `Actor.replica(peer_id)` is a copy of another peer's actor (`.represents("player" | "agent")`); `Actor {}` takes part but decides nothing. Builders: `label`, `avatar`, `order`, `remember(key)` (restores the avatar last chosen under `key` from `actor-avatars.json` in the user config directory, and saves later `set_avatar` changes; put it after `avatar`). Methods: `label()`, `avatar()`, `kind()` (`actor`, `player`, `agent`, `replica`), `represents()`, `order()`, `peer()`, `body()`, `set_label(text)`, `set_avatar(id)`, `set_body(component | null)`. A label or avatar change pushes `ActorChanged` on the actor; adding or removing an actor pushes the unscoped `ActorsChanged`. `query_all("actor")` finds every kind. See [actors and agents](../../task/actors-and-agents.md).
**Directly constructible** as `Actor`, `Player` and `Agent`. Sources: [Rust implementation](../../../src/engine/ecs/component/actor.rs) and [MMS registry](../../../src/scripting/registries/actor_registry.rs).
```mms parse-only
Agent.script().label("CPU 1").avatar("miku").order(1) {}
```

### `RouterComponent`
<!-- catalog:component source="RouterComponent" mms="direct" names="Router" -->
Routes selected signals between scopes according to configured routing rules. Use it when a tree needs this state or behavior. RX/pipeline systems; registration intents and routed events are the important signals.
**Directly constructible** as `Router`. Sources: [Rust implementation](../../../src/engine/ecs/component/router.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Router {}
```

### `SerializeComponent`
<!-- catalog:component source="SerializeComponent" mms="direct" names="Serialize" -->
Carries serialize state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Serialize engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Serialize`. Sources: [Rust implementation](../../../src/engine/ecs/component/serialize.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Serialize {}
```

### `SignalObserverRouterComponent`
<!-- catalog:component source="SignalObserverRouterComponent" mms="direct" names="ObserverRouter" -->
Filters named data events before they reach observers in a routed subtree. Use it when a tree needs this state or behavior. RX/pipeline systems; registration intents and routed events are the important signals.
**Directly constructible** as `ObserverRouter`. Sources: [Rust implementation](../../../src/engine/ecs/component/signal_observer_router.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
ObserverRouter {}
```

### `SignalRouteUpwardComponent`
<!-- catalog:component source="SignalRouteUpwardComponent" mms="direct" names="SignalRouteUpward" -->
Projects a named event from one scope upward under another name. Use it when a tree needs this state or behavior. RX/pipeline systems; registration intents and routed events are the important signals.
**Directly constructible** as `SignalRouteUpward`. Sources: [Rust implementation](../../../src/engine/ecs/component/signal_route_upward.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
SignalRouteUpward {}
```

## Animation, rigging, and poses

### `AnimationComponent`
<!-- catalog:component source="AnimationComponent" mms="direct" names="Animation" -->
Carries animation state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Animation engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Animation`. Sources: [Rust implementation](../../../src/engine/ecs/component/animation.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Animation {}
```

### `AvatarBodyYawComponent`
<!-- catalog:component source="AvatarBodyYawComponent" mms="direct" names="AvatarBodyYaw" -->
Carries avatar body yaw state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Directly constructible** as `AvatarBodyYaw`. Sources: [Rust implementation](../../../src/engine/ecs/component/avatar_body_yaw.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AvatarBodyYaw {}
```

### `AvatarControlComponent`
<!-- catalog:component source="AvatarControlComponent" mms="direct" names="AvatarControl" -->
Carries avatar control state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Directly constructible** as `AvatarControl`. Sources: [Rust implementation](../../../src/engine/ecs/component/avatar_control.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AvatarControl {}
```

Pass both arm IK policies in one ordinary MMS table:

```mms
AVC {
    arm_ik({
        left = {
            pole_direction = [1.0, -1.5, 1.0]
            copy_end_rotation = true
            weight = 1.0
            forbidden_bend_normal_z_degrees = [[-178.0, -115.0], [-100.0, -60.0]]
        }
        right = { pole_direction = [-1.0, -1.5, 1.0] }
    })
}
```

`left` and `right` are optional; an omitted side retains its current authored policy or engine default. All fields inside each arm table are optional. Pole directions are body-local; bend-normal ranges are degrees around body-local +Z. An empty range list means no exclusions. Unknown fields and invalid arm settings are rejected before either arm is changed.

The individual `left_two_bone_ik(config)` and `right_two_bone_ik(config)` methods remain available. Each side may be configured only once, including through `arm_ik`; customize preset tables before passing them to AVC. Scene saving emits a single `arm_ik` call with the resolved settings, rather than preserving the factory reference.

The studio-stage examples and IK inspection scene use the shared prototype in [`assets/components/arm_ik/vroid.mms`](../../../assets/components/arm_ik/vroid.mms):

```mms
import { vroid_arm_ik_bend_plane_prototype } from "../assets/components/arm_ik/vroid.mms"
AVC { arm_ik(vroid_arm_ik_bend_plane_prototype()) }
```

This preset carries both downward pole hints and the two inspection-scene left-arm exclusions. Right-arm exclusions are empty; live XR evaluation is still needed.

### `BoneRestPoseComponent`
<!-- catalog:component source="BoneRestPoseComponent" mms="engine-only" names="" -->
Stores an imported bone rest pose used by skinning and pose systems. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Engine-only.** Direct MMS construction is unavailable; loading `GLTF` is the public path that indirectly creates imported bone rest-pose components. Sources: [Rust implementation](../../../src/engine/ecs/component/bone_rest_pose.rs).
```mms parse-only
GLTF.uri("model.glb")
```

### `IKChainComponent`
<!-- catalog:component source="IKChainComponent" mms="direct" names="IKChain" -->
Carries ik chain state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Directly constructible** as `IKChain`. Sources: [Rust implementation](../../../src/engine/ecs/component/ik_chain.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
IKChain {}
```

### `KeyframeComponent`
<!-- catalog:component source="KeyframeComponent" mms="direct" names="Keyframe" -->
Carries keyframe state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Keyframe engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Keyframe`. Sources: [Rust implementation](../../../src/engine/ecs/component/keyframe.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Keyframe.at(0)
```

### `PoseCaptureComponent`
<!-- catalog:component source="PoseCaptureComponent" mms="direct" names="PoseCapture" -->
Carries pose capture state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Directly constructible** as `PoseCapture`. Sources: [Rust implementation](../../../src/engine/ecs/component/pose_capture.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
PoseCapture {}
```

### `PoseCaptureLibraryComponent`
<!-- catalog:component source="PoseCaptureLibraryComponent" mms="direct" names="PoseCaptureLibrary" -->
Carries pose capture library state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Directly constructible** as `PoseCaptureLibrary`. Sources: [Rust implementation](../../../src/engine/ecs/component/pose_capture.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
PoseCaptureLibrary {}
```

### `PoseCapturePoseComponent`
<!-- catalog:component source="PoseCapturePoseComponent" mms="direct" names="PoseCapturePose" -->
Carries pose capture pose state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. glTF, animation, avatar, IK, or pose systems; lifecycle intents and `GltfInitialized` are relevant.
**Directly constructible** as `PoseCapturePose`. Sources: [Rust implementation](../../../src/engine/ecs/component/pose_capture.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
PoseCapturePose("idle")
```

### `ArmatureComponent`
<!-- catalog:component source="ArmatureComponent" mms="configured" names="" -->
Skins the renderables under it to a separately referenced `Joint` tree: `joints(root)` with `give_automatic_weights()`, or `capture_rest_pose()` to record rest poses without weights. Diagnostics are runtime only.
**Directly constructible** through the configured MMS registry as `Armature`. Sources: [Rust implementation](../../../src/engine/ecs/component/rigging.rs) and [configured registry](../../../src/scripting/configured_registry.rs).
```mms parse-only
Armature {}
```

### `JointComponent`
<!-- catalog:component source="JointComponent" mms="configured" names="" -->
Marks a transform as one joint in an `Armature`'s joint tree.
**Directly constructible** through the configured MMS registry as `Joint`. Sources: [Rust implementation](../../../src/engine/ecs/component/rigging.rs) and [configured registry](../../../src/scripting/configured_registry.rs).
```mms parse-only
T { Joint {} }
```

### `WalkingIkComponent`
<!-- catalog:component source="WalkingIkComponent" mms="direct" names="WalkingIK" -->
Optional direct child of AvatarControl holding procedural walking tuning. Without it, AvatarControl's own walking settings supply the gait.
**Directly constructible** as `WalkingIK`. Sources: [Rust implementation](../../../src/engine/ecs/component/walking_ik.rs), [MMS walking IK registry](../../../src/scripting/registries/walking_ik_registry.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
WalkingIK {}
```

### `MorphTargetMapComponent`
<!-- catalog:component source="MorphTargetMapComponent" mms="direct" names="MorphTargetMap" -->
An explicit semantic map from names to a GLTF instance's morph targets.
**Directly constructible** as `MorphTargetMap`. Sources: [Rust implementation](../../../src/engine/ecs/component/morph_target.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
MorphTargetMap {}
```

### `MorphTargetBindingComponent`
<!-- catalog:component source="MorphTargetBindingComponent" mms="engine-only" names="" -->
Connects one imported primitive renderable to its owning glTF instance by structural target index.
**Engine-only.** Created by GLTF import for each primitive with morph targets. Sources: [Rust implementation](../../../src/engine/ecs/component/morph_target.rs).
```mms parse-only
GLTF {}
```

## Editor and gizmos

### `EditorComponent`
<!-- catalog:component source="EditorComponent" mms="direct" names="Editor" -->
Carries editor state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Editor engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Editor`. Sources: [Rust implementation](../../../src/engine/ecs/component/editor.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Editor {}
```

### `EditorUIComponent`
<!-- catalog:component source="EditorUIComponent" mms="direct" names="EditorUI" -->
Owns the shared editor workspace and its canonically ordered typed panel specifications. `EditorUI {}` enables every panel with default configuration.
**Directly constructible** as `EditorUI`. Sources: [Rust implementation](../../../src/engine/ecs/component/editor_ui.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
EditorUI { panels([{ panel = "settings" config = {} }]) }
```

### `GridComponent`
<!-- catalog:component source="GridComponent" mms="direct" names="Grid" -->
Carries grid state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Grid engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Grid`. Sources: [Rust implementation](../../../src/engine/ecs/component/grid.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Grid {}
```

### `GridBindingComponent`
<!-- catalog:component source="GridBindingComponent" mms="direct" names="GridBinding" -->
Persists the grid used to snap a manipulated transform. Place it directly under
that transform and pass a grid owner transform handle or selector. Live handles
serialize as GUID references, preserving the association across save and load.
**Directly constructible** as `GridBinding`. Sources: [Rust implementation](../../../src/engine/ecs/component/grid_binding.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
GridBinding.grid("#grid_transform")
```

## Other engine components

### `AmbientLightComponent`
<!-- catalog:component source="AmbientLightComponent" mms="direct" names="AmbientLight" -->
Carries ambient light state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `AmbientLight`. Sources: [Rust implementation](../../../src/engine/ecs/component/ambient_light.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AmbientLight {}
```

### `DirectionalLightComponent`
<!-- catalog:component source="DirectionalLightComponent" mms="direct" names="DirectionalLight" -->
Carries directional light state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `DirectionalLight`. Sources: [Rust implementation](../../../src/engine/ecs/component/directional_light.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
DirectionalLight {}
```

### `PointLightComponent`
<!-- catalog:component source="PointLightComponent" mms="direct" names="PointLight" -->
Carries point light state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `PointLight`. Sources: [Rust implementation](../../../src/engine/ecs/component/point_light.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
PointLight {}
```

`set_intensity(value)` and `set_distance(metres)` change a PointLight or a TubeLight while it runs.

### `SpotLightComponent`
<!-- catalog:component source="SpotLightComponent" mms="direct" names="SpotLight" -->
Carries spot light state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. Rendering systems; lifecycle registration/removal intents connect it to visual state.
**Directly constructible** as `SpotLight`. Sources: [Rust implementation](../../../src/engine/ecs/component/spot_light.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
SpotLight {}
```

### `TubeLightComponent`
<!-- catalog:component source="TubeLightComponent" mms="direct" names="TubeLight" -->
A line light: a segment `length` long along its transform's local Z, centred on it (a fluorescent tube, a strip light). Each surface point is lit from the nearest point on the segment, falling off with distance as a point light does, so a row of lamps lights evenly along its length. Shaders on the shared light include (`assets/shaders/include/mesh_surface_lights.glsl`) light it as a tube; others light it as a point at its middle. Rendering systems; lifecycle registration/removal intents connect it to visual state. Short name `TL`.
**Directly constructible** as `TubeLight`. Sources: [Rust implementation](../../../src/engine/ecs/component/tube_light.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
TubeLight.intensity(2.4).distance(9.0).length(43.5).color(1.0, 0.98, 0.93) {}
```

### `TransitionComponent`
<!-- catalog:component source="TransitionComponent" mms="direct" names="Transition" -->
Carries transition state used when that engine feature is present in a component tree. Use it when a tree needs this state or behavior. The Transition engine subsystem; its component lifecycle is processed at signal drain points.
**Directly constructible** as `Transition`. Sources: [Rust implementation](../../../src/engine/ecs/component/transition.rs) and [MMS registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transition {}
```

### Zone events and teleportation

`Zone.enable_events()` opts into `ZoneEntered` and `ZoneExited` events for enabled
slide and sensor collidables. Use `Collidable.sensor().movement_target(item)` on
an item probe that should participate in overlap events without pushing bodies
or receiving contact corrections. Event payloads identify the observing zone,
item zone, collidable and its movement target. See
[Zone events and teleport pits](../../task/zone-enter-events-and-teleport-pits.md)
for filtering, crossing and lifecycle rules.

`Zone.receive_drops(index)` checks for overlap once when a pointer releases a
held item. A `Grabbable.attachment_index(index)` can enter receivers at its
index or higher; read the index as a size, smaller fitting more places.
Items with no authored index count as 0, so receivers below 0 take only items
marked that small: the avatar wrist slots (`receive_drops(-1)`) take items
marked `attachment_index(-1)`, which fit the 0 slots too.
The matching zone gets a `ZoneDropped` event and its handler can attach the
released transform.

```mms parse-only
let holster = Zone.sphere(0.12).receive_drops(0) {}
T.position(0.2, 0.8, 0.0) { holster }
on(holster, "ZoneDropped", fn(event) {
    let pose = event.target.world_trs()
    holster.attach(event.target)
    event.target.world_trs(pose)
})
```

`Velocity.reset()` clears linear speed, grounded state, and contact/observer
sweep history for its driven transform. It preserves enabled state, rotation
basis and gravity configuration, and does not move or animate the rig.

```mms
let velocity = query("/[name='desktop_avatar_velocity']")
velocity.reset()
```

`rig.update_transform([x, y, z])` updates local position while retaining rotation
and scale. The existing three-array form still updates all three channels.
The reusable [teleport pit prefab](../../../assets/components/teleport_pit.mms)
uses a normal pose update and a separate Velocity reset. Capturing Velocity in a
closure avoids querying it on every event.

`Collidable.static().friction(0.8)` authors a surface friction coefficient.
The default is zero; friction reduces physical tangential Velocity during fixed
contact steps and does not damp airborne motion or change Input speed. See
[surface friction](../../task/surface-friction-for-static-collidables.md).

`Collidable.obstacle()` blocks movers but never moves, observes or supports
standing: moving obstacles such as an avatar's limbs. `CollisionContext`
`.overlay(true)` makes a context every nearby mover queries (within 8 m of
its frame, up to eight spaces per mover) in addition to its own, while a mover
still ignores overlay zones under its own body. Detailed avatars
(`collision_detail("detailed")`) put leg and foot obstacles in an overlay
context of their own and stop their capsule acting as an obstacle, so a small
avatar can walk between a big one's legs but not through them. In crawling
and hands-and-knees posture an avatar's capsule becomes a low sphere of 0.75x
its radius resting on the same floor point.

### `UdpSocketComponent`
<!-- catalog:component source="UdpSocketComponent" mms="direct" names="UdpSocket" -->
A first-class socket handle shared by typed channels. See [channel authoring](../typed-udp-channels.md).
```mms parse-only
UdpSocket.bind("127.0.0.1:7011") {}
```

### `UdpChannelComponent`
<!-- catalog:component source="UdpChannelComponent" mms="indirect" names="UdpPublication,UdpSubscription" -->
Runtime channel handles created by socket.publish/subscribe, configured through ordinary methods and activated by normal emission/attachment. Receive bindings take options tables. These handles are excluded from scene serialization.
```mms parse-only
import { vec3 } from "types"
let socket = UdpSocket.bind("127.0.0.1:7011") {}
let channel = socket.subscribe("position").from("127.0.0.1:7012").type(vec3)
channel
```

### `PoseInputComponent`
<!-- catalog:component source="PoseInputComponent" mms="direct" names="PoseInput" -->
Marks an externally driven head-target hierarchy for local AVC/IK without polling hardware. Hand targets use XRHand.external(true).
```mms parse-only
PoseInput { T {} }
```

### `MediaPipeTrackingComponent`
<!-- catalog:component source="MediaPipeTrackingComponent" mms="direct" names="MediaPipeTracking" -->
Webcam body tracking from the MediaPipe sidecar (`tools/mediapipe`). Receives `mediapipe.body.v1` natively, filters it and expresses it in the nearest Transform's space with the floor at y = 0. As a child of AVC, `.legs(true)` drives the legs from the webcam under the XR-driven pelvis. Runtime methods: `calibrate()` (stand naturally first), `tracking()`, `calibrated()`, `latency_ms()`. See [MediaPipe body tracking](../mediapipe-body-tracking.md).
```mms parse-only
T { MediaPipeTracking.on().from("127.0.0.1:7301").debug(true) }
```

### Shared eye calibration for camera-free avatars

`AvatarControl.eye_offset([x, y, z])` authors a finite eye-origin vector in
mapped camera-anchor local metres. It overrides camera-wrapper offset inference
for head/body initialization, so a remote avatar without a camera can use the
same calibration as its local counterpart. Omit it to retain camera-wrapper
inference. Camera-bearing rigs should author their actual camera wrapper at the
same offset. This is initialization configuration, not a live tracking setter.

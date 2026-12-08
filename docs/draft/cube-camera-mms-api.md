# CubeCamera: MMS API sketch

Status: implemented (2026-12-05) as below, unbuilt and untested on a GPU
yet. The engine side is tracked in
[docs/task/cube-camera-environment-maps.md](../task/cube-camera-environment-maps.md).
The example is [examples/dreams-of-fountains.mms](../../examples/dreams-of-fountains.mms):
`cargo run --release -- load examples/dreams-of-fountains.mms`.

Changed from the first sketch: the box lives only on the material (the
engine never used it), the probe has no `position()`/`box_min()`/
`box_max()` readers (pass the same values to the material), `exclude`
takes one renderable, the cube is stored mirrored in z (below), and
`refresh_every` is left for slice 4.

## In one picture

```text
  T (probe position)                      water renderable
  └─ CubeCamera ──bake()──▶ cube texture ──▶ Material input `environment: cube`
        size, faces, near, far, exclude          (samplerCube at set 1, binding 2)
```

A `CubeCamera` renders its surroundings into a cube texture when asked
(`bake()`), not every frame. A material declares a `cube` input and is
given the camera; its fragment shader samples the cube with whatever
direction it likes (usually the reflected view ray).

## CubeCamera

```js
let probe = CubeCamera
    .size(256)                  // pixels per face (default 256, up to 2048)
    .faces("+x -x +y +z -z")    // which faces render (default all six)
    .near(0.05).far(60.0)       // clip range for the bake (default 0.05..100)
    .exclude(water)             // its renderable isn't drawn into the cube (optional)
```

- **Position.** The probe sits at its parent transform's world position.
  Its faces are axis-aligned in world space; the parent's rotation and
  scale don't matter.
- **faces.** Named by world direction. Skipped faces aren't rendered and
  stay black. Water seen from above reflects upward, so `-y` (looking
  down into the water) is never sampled.
- **exclude(node).** Leaves the first renderable at or below `node` out of
  the bake, typically the reflective surface itself. One renderable.
- **bake().** Renders every enabled face on the next frame (one view per
  face, on the camera-capture path, each copied into its cube layer).
  `CaptureReady` fires on the probe when the cube is complete. Bake again
  whenever what it sees has changed enough to matter (lights off, a wall
  blown open). Bake a moment after load, once the meshes are on the GPU
  (the example waits half a second).
- **Box projection.** A cube map is exact only at its centre. The
  material intersects the reflected ray with the surroundings' box and
  samples toward that point, so nearby walls line up. The box and the
  probe's position are ordinary material inputs (below).

## Materials: a `cube` input

```js
import { f32, vec3, cube } from "types"

let definition = MaterialDefinition(MaterialBase.wave_grid())
    .fragment("assets/shaders/pond-water.frag")
    .inputs({
        time_seconds: f32, big_height: f32, big_length: f32,  // wave_grid reads these three first
        ripple_height: f32, reflection_strength: f32, water_color: vec3,
        probe_position: vec3, box_min: vec3, box_max: vec3,
        environment: cube
    })
let water_material = Material(definition).inputs({
    time_seconds = 0.0 big_height = 0.02 big_length = 1.4
    ripple_height = 0.01 reflection_strength = 0.8 water_color = [0.05, 0.16, 0.18]
    probe_position = [0.0, 1.8, 1.9] box_min = [-12.0, -0.5, -12.0] box_max = [12.0, 9.0, 12.0]
    environment = probe
})
```

- A `cube` input isn't a uniform: the material keeps the probe's component
  id, and the renderer binds whatever cube that probe holds to
  `layout(set = 1, binding = 2) uniform samplerCube environment;`. It takes
  no space in the uniform block. One cube input per definition, plus at
  least one numeric input.
- Until the probe has baked (or without a probe), a black cube is bound.
- **The cube is stored mirrored in z.** Vulkan lays cube faces out
  left-handed; the engine renders them with ordinary right-handed
  cameras, so sample a world direction `d` as `vec3(d.x, d.y, -d.z)`.
- `material.set_input("environment", other_probe)` swaps cubes, like any
  input.
- Works on any base: `MaterialBase.wave_grid()` for moving water,
  `MaterialBase.surface()` for chrome, glass or wet tiles.

In the shader (box projection, about ten lines):

```glsl
layout(set = 1, binding = 2) uniform samplerCube environment;

vec3 environment_direction(vec3 position, vec3 direction) {
    vec3 far_side = mix(pond.box_min, pond.box_max, step(0.0, direction));
    vec3 t = (far_side - position) / direction;
    float hit = min(min(t.x, t.y), t.z);
    vec3 d = position + direction * hit - pond.probe_position;
    return vec3(d.x, d.y, -d.z);   // the cube's z mirror
}

// in main(): ripple normal as now, then
vec3 reflected = reflect(-view_dir, normal);
vec3 sky = texture(environment, environment_direction(v_world_pos, reflected)).rgb;
color = mix(pond.water_color, sky, fresnel * pond.reflection_strength);
```

## Example: a fountain in a pond

[examples/dreams-of-fountains.mms](../../examples/dreams-of-fountains.mms)
(the pond is `fountain_pond` in
[assets/components/dreams_of_fountains_world.mms](../../assets/components/dreams_of_fountains_world.mms);
shader: [assets/shaders/pond-water.frag](../../assets/shaders/pond-water.frag)):
a round pond with a lathed stone rim and a lathed three-tier fountain, in
a walled courtyard with four coloured pillars. The water is a lathed disc
(25 rings) on `MaterialBase.wave_grid()`, reflecting a five-face probe
1.5 m above the water in front of the fountain (a probe inside the
fountain's column would leave the fountain out of its own reflection).

What happens at run time:

1. Half a second in: `bake()` renders five faces (256² each) without the
   water itself. `CaptureReady` fires.
2. Every frame after: the water's vertices heave (wave_grid), its fragment
   shader ripples the normal, reflects the view ray, box-projects it and
   samples the cube once. No extra views, no extra passes.
3. Moving things (people, mittens) don't appear in the reflection. If
   the courtyard changes, call `probe.bake()` again.

## Open questions

- **Box by hand or from geometry?** The box is typed into the material.
  A helper taking a room's bounds would save measuring.
- **probe_position / box inputs.** Passed by hand. The engine could fill
  reserved fields automatically when an input is a `cube`; explicit is
  simpler to start with.
- **A shared GLSL include** for `environment_direction` (and the z
  mirror), once a second material samples a cube.
- **Lathed water disc.** Its triangles get long toward the rim; a
  dedicated `R.disc(radius, rings, segments)` would give even waves.
- **Fog.** See below.

## Fog

There is no global fog today. Vulkan has no fixed-function fog (that was
old OpenGL); fog is shader math, a mix toward a fog colour by distance:

```glsl
float fog = 1.0 - exp(-distance_to_eye * fog_density);
color = mix(color, fog_color, fog);
```

The ocean already does this inside its own shader (`ocean.frag`,
`fog_distance`). A global fog would mean:

1. fog colour, density and start in the per-frame `CameraUBO` (set 0,
   binding 0, which every material already reads), set from MMS
   (`Fog.color(...).density(...)` on the scene, or a graphics setting);
2. the same two lines at the end of every built-in fragment shader and
   in custom materials. Custom materials are plain GLSL without a shared
   include today, so each would add them (or we add an include).

It's cheap on the GPU (a few instructions per pixel) and needs no extra
pass, so it suits the XR2 too. It would also hide the far LOD switches.
Worth its own ticket if you want it.

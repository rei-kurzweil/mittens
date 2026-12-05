# CubeCamera: MMS API sketch

Status: draft for review (2026-12-04). Nothing here is implemented yet.
The engine side is planned in
[docs/task/cube-camera-environment-maps.md](../task/cube-camera-environment-maps.md);
this page settles what scene authors write first.

## In one picture

```text
  T (probe position)                      water renderable
  └─ CubeCamera ──bake()──▶ cube texture ──▶ Material input `environment: cube`
        size, faces, box, exclude                (samplerCube at set 1, binding 2)
```

A `CubeCamera` renders its surroundings into a cube texture when asked
(`bake()`), not every frame. A material declares a `cube` input and is
given the camera; its fragment shader samples the cube with whatever
direction it likes (usually the reflected view ray).

## CubeCamera

```js
let probe = CubeCamera
    .size(256)                  // pixels per face (default 256)
    .faces("+x -x +y +z -z")    // which faces render (default all six)
    .near(0.05).far(60.0)       // clip range for the bake
    .box([-6.0, 0.0, -6.0], [6.0, 4.0, 6.0])   // the room, world space (optional)
    .exclude(water)             // not drawn into its own cube (optional, repeatable)
```

- **Position.** The probe sits at its parent transform's world position.
  Its faces are axis-aligned in world space; the parent's rotation and
  scale don't matter.
- **faces.** Skipped faces aren't rendered, and hold the clear colour.
  Water seen from above reflects upward, so `-y` (looking down into the
  water) is never sampled.
- **box.** A cube map is exact only at its centre. With a box, the shader
  intersects the reflected ray with the box and samples toward that
  point, so nearby walls line up (box projection). Leave it out for an
  open space; then the cube acts as if everything were far away.
- **exclude(node).** Leaves that subtree out of the bake, typically the
  reflective surface itself.
- **bake().** Renders every enabled face once, over the next frame or two.
  `CaptureReady` fires on the probe when the cube is complete. Bake again
  whenever what it sees has changed enough to matter (lights off, a wall
  blown open).
- **refresh_every(seconds)** (optional). Re-bakes one face per frame,
  round-robin, so a slowly changing place stays current at the cost of
  one small view per frame.

Fields readable from scripts: `probe.position()`, `probe.box_min()`,
`probe.box_max()`, for passing to the material (below).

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
    probe_position = probe.position() box_min = probe.box_min() box_max = probe.box_max()
    environment = probe
})
```

- A `cube` input isn't a uniform: it binds the probe's cube texture to
  `layout(set = 1, binding = 2) uniform samplerCube environment;`. One
  cube input per definition to begin with.
- Until the probe has baked (or without a probe), a black cube is bound.
- `material.set_input("environment", other_probe)` swaps cubes, like any
  input.
- Works on any base: `MaterialBase.wave_grid()` for moving water,
  `MaterialBase.surface()` for chrome, glass or wet tiles.

In the shader (box projection, about ten lines):

```glsl
layout(set = 1, binding = 2) uniform samplerCube environment;

vec3 box_projected(vec3 position, vec3 direction) {
    vec3 far_side = mix(material.box_min, material.box_max, step(0.0, direction));
    vec3 t = (far_side - position) / direction;
    float hit = min(min(t.x, t.y), t.z);
    return position + direction * hit - material.probe_position;
}

// in main(): ripple normal as now, then
vec3 reflected = reflect(-view_dir, normal);
vec3 sky = texture(environment, box_projected(world_position, reflected)).rgb;
color = mix(material.water_color, sky, fresnel * material.reflection_strength);
```

## Example: a fountain in a pond

A round pond with a lathed stone rim, a lathed three-tier fountain in the
middle, and wavy water reflecting both from a probe above the water.

```js
import { f32, vec3, cube } from "types"

// Profiles are [radius, height] (R.lathe): faces out while climbing,
// in while descending.
let RIM = [[3.2, 0.0], [3.2, 0.35], [3.05, 0.42], [2.9, 0.38], [2.85, 0.0]]
let FOUNTAIN = [
    [0.9, 0.0], [0.85, 0.25], [0.35, 0.35], [0.3, 0.9],           // foot and column
    [1.1, 0.95], [1.15, 1.05], [1.05, 1.1], [0.3, 1.05],          // lower bowl
    [0.22, 1.6], [0.6, 1.65], [0.62, 1.72], [0.55, 1.75], [0.2, 1.72],  // upper bowl
    [0.12, 2.1], [0.0, 2.2]                                       // finial
]
let WATER_Y = 0.28
let WATER_RADIUS = 2.9

// The water as a lathed disc: many rings so the wave_grid vertex stage
// has vertices to move (a flat profile descending to the centre).
fn water_disc() {
    let profile = []
    for i in range(25) { profile.push([WATER_RADIUS * (1.0 - i / 24.0), 0.0]) }
    return profile
}

export fn fountain_pond() {
    let water = T.position(0.0, WATER_Y, 0.0) { name = "pond_water" }

    let probe = CubeCamera.size(256).faces("+x -x +y +z -z").near(0.05).far(80.0)
        .box([-12.0, -0.5, -12.0], [12.0, 9.0, 12.0])   // the courtyard round the pond
        .exclude(water)

    let definition = MaterialDefinition(MaterialBase.wave_grid())
        .fragment("assets/shaders/pond-water.frag")
        .inputs({
            time_seconds: f32, big_height: f32, big_length: f32,
            ripple_height: f32, reflection_strength: f32, water_color: vec3,
            probe_position: vec3, box_min: vec3, box_max: vec3,
            environment: cube
        })
    let water_material = Material(definition).inputs({
        time_seconds = 0.0 big_height = 0.015 big_length = 1.2
        ripple_height = 0.008 reflection_strength = 0.85 water_color = [0.04, 0.14, 0.16]
        probe_position = [0.0, WATER_Y + 1.5, 0.0]
        box_min = [-12.0, -0.5, -12.0] box_max = [12.0, 9.0, 12.0]
        environment = probe
    })
    // Bound with let before attach (an inline node isn't built until bound).
    let surface = R.lathe(water_disc(), 64) { water_material C.rgba(1.0, 1.0, 1.0, 0.9) }
    water.attach(surface)

    let root = T {
        name = "fountain_pond"
        R.lathe(RIM, 64) { Material(MaterialDefinition.anime()) C.rgba(0.62, 0.60, 0.56, 1.0) }
        R.lathe(FOUNTAIN, 48) { Material(MaterialDefinition.anime()) C.rgba(0.80, 0.78, 0.72, 1.0) }
        water
        T.position(0.0, WATER_Y + 1.5, 0.0) { probe }
    }

    // The waves move (one input write a frame) and the cube is baked once,
    // after the scene round the pond is built.
    let state = { time = 0.0 }
    on_global("FrameTick", fn(event) {
        state.time = state.time + event.dt_sec
        water_material.set_input("time_seconds", state.time)
    })
    probe.bake()
    return { root = root probe = probe }
}
```

What happens at run time:

1. The first frame or two: `bake()` renders five faces (256² each) from
   1.5 m above the water, without the water itself. `CaptureReady` fires.
2. Every frame after: the water's vertices heave (wave_grid), its fragment
   shader ripples the normal, reflects the view ray, box-projects it and
   samples the cube once. No extra views, no extra passes.
3. Moving things (people, mittens) don't appear in the reflection. If
   the courtyard changes, call `probe.bake()` again.

## Open questions

- **Box by hand or from geometry?** `.box(min, max)` is explicit. A
  `.box_from(node)` (the bounds of a room's walls) would save measuring.
- **probe_position / box inputs.** Passed by hand above. The engine could
  fill reserved fields automatically when an input is a `cube`; explicit
  is simpler to start with.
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

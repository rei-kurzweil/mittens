# Cube cameras and environment-map reflections

Status: approved 2026-12-04 (baked cube maps, option 2). Slices 1 and 2
implemented 2026-12-05 with the example
[examples/dreams-of-fountains.mms](../../examples/dreams-of-fountains.mms);
unbuilt, awaiting a build and a look on the GTX 1080 and Focus 3 before
slice 3 (the pool). A new rendering feature, approved as a scope change
(AGENTS.md).

## Why

The indoor pool's water (`rooms/indoor-pool.mms`, a planar-reflective
material) is a mirror: each frame it renders the scene again from a
mirrored camera, once per eye. The perf recording in the pool hall went
from 2 views to 4:

| | 2 views (no water) | 4 views (water) |
|---|---|---|
| `record_ms` | ~10 | ~12.5, with fewer objects drawn |
| `gpu_ms` | 3–5 | 6–7 |

Each extra view pays the full per-draw recording cost. The water is seen
from above with ripples, which hide almost all reflection detail, so a
full per-eye planar reflection costs much more than it adds.

The graphics settings' Mirrors toggle covers the water: switched off,
mirror captures pause and keep their last image (the reflection freezes;
the two extra views go away).

## Options

1. **One shared reflection camera.** Keep the planar reflection, but
   render it once from between the eyes at reduced resolution and only
   for what's above the water in its room; the material distorts it with
   its analytic ripples. 4 views become 3 (or 2 with multiview), and the
   reflection still shows people and mittens moving. The parallax error
   between the eyes is small on rippled water.
2. **Baked environment maps (this proposal).** A cube camera renders its
   surroundings into a cube texture once, or now and then. Materials
   sample it with the reflected view direction. No extra views per frame.
   Moving things don't appear in it.
3. **Both.** A baked cube for the room, and a planar reflection only for
   true mirrors (washrooms), where people expect to see themselves.

## Proposal

### CubeCamera (component) and CubeCameraSystem

- `CubeCamera.size(256).faces("+x -x +y +z -z")` under a transform: the
  probe's position. Its texture is `capture.cube.<guid>`.
- **Faces.** A cube has 6 faces; a probe can skip the ones nothing samples.
  Water seen from above reflects upward, so its probe skips `-y` (5
  faces). Skipped faces are cleared to the probe's ambient colour.
  A hemisphere (one wide render) isn't possible with ordinary
  rasterization past 180 degrees; 5 faces is the simple version.
- **Updates.**
  - `bake()` renders every face once, through the existing capture path
    (the same one `camera.capture()` and the security monitors use),
    emitting `CaptureReady` when done.
  - `refresh_every(seconds)` re-bakes one face per frame,
    round-robin, for slowly changing rooms (lights switching, damage).
  - Default: bake once when the room loads (room graph `on_load`).
- **Box projection.** A cube map is exact only at its centre. For a
  rectangular room, the material intersects the reflected ray with the
  room's box (`CubeCamera.box(min, max)`) and samples toward that point
  (parallax-corrected cube map). The pool hall is a box, so this fits well.

### Material base input

- A material base capability `environment_cube` (like `planar_reflection`
  today): the definition declares a cube texture input, bound from a
  `CubeCamera`'s texture, plus the box. Generic, so any custom material
  can use it (water, chrome, glass, wet floors).
- The water definition switches from planar to cube: ripple normals as
  now, then `reflect(view, normal)` box-projected into the cube.

### Graphics settings

Reflections: `planar` (today), `baked` (cube), `off`. "Baked" makes every
planar surface that also has a cube fall back to it.

## Constraints

- **Android.** Generic custom materials only (AGENTS.md). The cube input
  is a base contract, so it fits; the Android renderer needs a cube
  sampler binding. Desktop first; Android in its own slice.
- **XR2 tiling.** A bake renders into its own cube target once; no
  per-frame intermediate targets or copies.
- **Mirrors stay planar.** Washroom mirrors keep planar captures (people
  expect to see themselves); they already switch on only while someone's
  in the room.

## Slices

1. Done: cube render target (6-layer `CUBE_COMPATIBLE` image, cube view,
   cleared black on creation) and `CubeCamera` baking its enabled faces
   through the camera-capture path, one offscreen view per face, each
   copied into its layer (`cube_camera_captures.rs`,
   `vulkano_cube_captures.rs`). Faces are stored mirrored in z (Vulkan's
   cube layout is left-handed; the faces render with ordinary cameras).
2. Done: a `cube` material input type (any base, not only a new
   `environment_cube` base): reflection accepts a `samplerCube` at set 1,
   binding 2 exactly when the definition declares one; the shared material
   set layout gained binding 2, written only for those definitions; a
   black cube until the probe bakes; reused commands re-record when a
   probe's cube appears. Box projection is shader code
   (`assets/shaders/pond-water.frag`).
   Not yet: cube targets of deleted probes are kept until the renderer
   goes (a few MB each); `exclude` takes one renderable.
3. Pool water on the cube; probe in the pool hall, baked on room load.
4. Graphics setting for reflections; round-robin refresh.
5. Android: cube sampler in the generic material path.

## Validation

- In the pool hall: `views` back to 2, `record_ms` down by the
  reflection's share (~2.5 ms), `gpu_ms` down ~2 ms.
- Side by side: the rippled water with the cube vs. planar; the hall's
  walls, windows and lights line up in the reflection (box projection).
- A bake hitch: time one bake (5 faces at 256²) on the GTX 1080 and the
  Focus 3; it should be one frame's work or spread over five.

API sketch: [docs/draft/cube-camera-mms-api.md](../draft/cube-camera-mms-api.md).

Related: [multiview slices](material-pipeline-multiview-slices.md) (halves
recording for stereo views, planar or not),
[mirror viewer families](mirror-viewer-family-captures.md).

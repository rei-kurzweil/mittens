# Mittens 0.13.0 release notes

This release pairs `mittens-engine 0.13.0` with `meow-meow-script 0.13.0`.
`mittens-query` remains at `0.6.1`. The new `brushy-brushy` linter (`0.1.0`)
is published with them (the engine's `brushy` subcommand depends on it); the
private Android host (`0.1.0`) is a workspace member that is not published. The desktop window title displays `mittens 0.13.0`.

These highlights cover changes since the 0.12.0 release.

In short:

- **Meow Meow Script** gets type annotations and a linter for them, and drops
  `.new(...)`, `|>` and the `->` query operator. An opt-in bytecode VM runs
  the whole language.
- **Controller vibration**: scripts list haptic motors and vibrate them.
- **Paths**: `Path` and `PathConstraint` put trains (or anything) on a track.
- **Rendering**: glow splats, levels of detail, rooms, tube lights, cube
  probes and in-scene cameras.
- **Physics and avatars**: riding and climbing moving vehicles, stairs,
  ragdolls, simulated hands, desktop holding.
- **Multiplayer**: voice chat, spatial audio and more replicated state.
- **`ttc_line_1`**: a rideable subway line, with raiders.

## Breaking changes

### Meow Meow Script syntax

- **Function return types use `->`.** Type annotations are new in this
  release (they are parsed and printed, not checked at run time). Parameters
  and `let` bindings take `: Type`; a function's return type follows its
  parameter list after `->`:

  ```mms parse-only
  export let speed: f32 = 2.0

  fn scale(v: vec3, by: f32) -> vec3 {
      return [v[0] * by, v[1] * by, v[2] * by]
  }
  ```

  The `fn scale(...): vec3 {` spelling, used on `main` during this cycle,
  no longer parses. Function type expressions in the type-system drafts are
  written `fn(A, B) -> R`.
- **`|>` is removed.** The forward-pipe operator was parsed but never
  evaluated; it is no longer a token.
- **The `->` query operator is removed.** `scope -> "selector"` (first match
  under `scope`) no longer parses. Use `query("#name")` / `query_all("sel")`,
  or a component's own `.query(...)` / `.query_all(...)` to search its
  subtree:

  ```mms parse-only
  // Before
  "#target_b" -> set_text("hi")
  // After
  query("#target_b").set_text("hi")
  ```

- In strict runtimes (as Mittens uses), an uppercase name that the runtime
  spec doesn't register is component syntax only at the head of a
  statement. Inside an expression it is a value, so `if x >= LIMIT { ... }`
  no longer parses `LIMIT { ... }` as a component. Imported names (other
  than `import ast`) now bind like `let`s for the same reason.

- **`.new(...)` is removed.** A component's default constructor is called
  by putting its arguments straight after its name; chained builders and a
  body follow as before. Every script in the repository is converted.

  ```mms parse-only
  // Before
  let model = GLTF.new("assets/models/mitten.glb") {}
  // After
  let model = GLTF("assets/models/mitten.glb") {}
  ```

### `meow-meow-script` Rust API

- `transform::QueryDesugarTransform` (unused) is removed, as are
  `BinOpKind::Pipe`, `BinOpKind::Query` and `TokenKind::PipeGt`. The VM's
  `QUERY` opcode is gone.
- `AssignmentStatement` gains `ty` and `Expression::Function` gains
  `annotations` (both `None` when absent); code that builds or
  exhaustively matches these needs updating.
- `Statement::TypeDecl { name, ty }`, `TokenKind::Question` and
  `TypeField::optional` are new; exhaustive matches on `Statement` and code
  that builds `TypeField` need updating.
- `TypeTag::Cube` is a new variant (a material input bound to a
  `CubeCamera`).
- `Host::component_removals()` is a new trait method with a default
  (`None`: check script fields before every callback, as before).
- `Type(args)` always calls the constructor registered under
  `POSITIONAL_COMPONENT_CONSTRUCTOR` (it used to call one named `new`, except
  for a hard-coded `XRHand`). Hosts register their default constructors
  under that name.
- The crate names no engine audio or visual vocabulary. `MusicNote` is no
  longer a standard builtin (`BuiltinTableKind::MusicNote` is removed), and
  the keyframe pass split asks the host: `Effect` (`Audio` / `Visual`),
  `ComponentBuilder::effect`, `RuntimeSpecBuilder::method_effect` and
  `receiver_effect`. Untagged calls run in both passes, as before. Mittens
  registers `MusicNote` (tagged audio), its audio components and its visual
  methods itself.
- `COMPONENT_SHORTFORMS`, `ComponentShortformEntry`,
  `expand_component_shortform` and `shortform_for_component` are removed:
  the crate names no components. Hosts declare short names as aliases on
  their components (`ComponentBuilder::alias`); Mittens' table is
  `src/scripting/component_shortforms.rs`.

### Engine and assets

- `assets/components/laser-machine-pistol.mms` is now
  `assets/components/machine-pistol.mms`; `laser_machine_pistol()` is
  `machine_pistol()` and its labels are `machine_pistol_*`.
- `assets/components/target_practice.mms` is split into
  `assets/components/characters/npc_mitten/`. `practice_target(options)` is
  `npc_mitten(options)` and `practice_health` is `local_health`.
- The Subway Station and Radio Tower scenes use the native `Room` and
  `RoomGraph` components instead of the MMS `room_graph` mock (the mock
  remains, and the puppy room still uses it).
- Physics steps at 90 Hz by default (was 120 Hz; test builds keep 120 Hz),
  and at most 4 fixed steps run per frame (was 8): below 30 fps physics runs
  slower than real time. `MITTENS_PHYSICS_HZ` and `MITTENS_PHYSICS_MAX_STEPS`
  override them.
- Text draws as one shared mesh per text by default;
  `Text.separate_glyphs(true)` keeps one renderable per glyph. Text uses the
  SDF atlas whenever its font has one, and the SDF material is unlit: lit
  world text opts out with `.sdf(false)`.
- `Input` drives its nearest `Transform` descendant, looking through
  non-transform nodes such as `Gravity` and `Velocity`, instead of only a
  direct child `Transform`.
- Audio is spatial by default while an `AudioObserver` exists: each
  `AudioOutput` is heard from its nearest transform, with falloff over
  `.range(min, max)` (default 1–40 m). `AudioOutput.flat()` opts out.
- The default avatar capsule radius is 0.21 m (was 0.28 m); scenes that set
  `capsule_radius` keep theirs.
- `rooftop_player` gives every player a built-in shield
  (`shield_mount = false` opts out).
- Input settings are saved to `input-settings.json` in the user config
  directory and persist across scenes.
- Escape no longer quits while a `PointerLock` holds the pointer; it frees
  the pointer first.
- The `desktop` feature now enables the new `voice` feature, which builds
  libopus from source through `opus 0.4`: desktop builds need cmake and a C
  compiler. Unix builds also depend on `libc` (for the run log).
- Pickup trucks reach 26 m/s in about 3.5 s on any ground
  (`Acceleration.reach_in(seconds)`). Scripted drivers keep to 6.5 m/s.
- Leg rockets no longer overheat; their heat, cooldown and bar are gone.
- `assets/images/flash_red_0.png` and `flash_red_1.png` are removed.

## Meow Meow Script (`meow-meow-script`)

- Annotations: `let x: T`, `export let x: T`, `fn f(a: T) -> R`. Stored on
  the AST and printed by the unparser; evaluation ignores them.
- `type` declarations name a table shape for annotations, typically an
  options table: `type LampOptions = { color: vec4, height?: f32 }` then
  `fn lamp(options: LampOptions)`. `name?:` marks an optional field; field
  types are names or nested records. Declarations are type-only (both
  evaluators skip them and bind nothing), so they can't be exported yet.
  `type` is not a keyword: it still works as an ordinary name.
- `Math.min` and `Math.max` (two or more numbers).
- `component["key"]` reads a script field (`null` when unset), as the VM
  does.
- Error messages for host-call type errors say what they got (null, a
  table, ...); index errors name what was indexed with what.
- Fewer per-callback costs: script fields are checked for removed
  components only when the host reports a removal since the last check.

### Meowbyte VM (opt-in)

A register bytecode VM, in `crates/meow-meow-script/src/vm/`. It is **off by
default**: the tree-walking evaluator still runs every scene. Set `MMS_VM=1`
(any value but `0`) to start Mittens scene sessions on the VM, for example
`MMS_VM=1 cargo run --release -- load examples/x.mms`. Hosts can call
`Session::use_vm()`.

- Names resolve at compile time to registers, Lua-style upvalues and module
  slots; no scope is copied at run time.
- It covers the language, closures, host calls, `on` callbacks, imports
  (including `import ast` and positional imports) and component
  expressions, including deferred keyframe bodies.
- Incremental garbage collection with a write barrier, triggered by heap
  growth, with each step bounded to 50 µs. `MMS_VM_GC=0` and
  `MMS_VM_GC_TRACE=1` are diagnostics.
- Measured on the interceptor scene with 2 NPCs: 0.133 ms of script time per
  frame against the tree walker's 0.168 ms; worst frame 0.62 ms with bounded
  collection steps (2.04 ms before).
- A differential harness (`vm_differential`, an ignored test) loads every
  example on both evaluators and compares errors, queued intents and the
  resulting components. The first full run matched 128 of 129 examples; the
  other was `pipe-demo.mms`, now deleted.

Typed instructions and vector values (meowbyte steps 8–9) are not started,
and the tree walker remains the reference.

### brushy-brushy (new)

`crates/brushy-brushy` lints MMS for the required type annotations that the
VM work plans to rely on:

- Named functions (`fn f` and `let f = fn`) annotate every parameter, and
  their return type when they return a value; exported `let`s annotate their
  type. Anonymous functions (callbacks) are exempt for now.
- `brushy-untyped.txt` at the workspace root lists scripts written before
  the rule, and a second section of newer scripts not annotated yet. The
  engine compiles it in and it may only
  shrink: a listed file that passes, or no longer exists, is an error.
- In the Mittens repository it parses scripts with the engine's vocabulary
  (components, settings namespaces, static APIs):
  the engine's `brushy` subcommand,
  `cargo run --release -- brushy check [PATH...]`, and
  `cargo test --test brushy` over every script. The crate's own binary parses
  with no host vocabulary (its allowlist is the working directory's
  `brushy-untyped.txt`); hosts pass their parser and allowlist to
  `cli::run` (or `cli::run_status` for a numeric exit status).
- brushy-brushy is published with the engine, which depends on it for the
  subcommand.
  `Runtime::parse_program_block` is now public for this.
- It skips hidden directories, `local` folders and `benchmarks/` (all
  gitignored), so a fresh clone checks the same scripts as a working copy.

Type names are not yet checked against known types, and there is no type
checker yet.

## Rendering

- `MaterialBase.splat()`: additive glow halos (point, line, rounded
  rectangle, ellipse) drawn in one instanced draw per mesh and material, on
  desktop and Android, now drawn on `R.octagon()`. `glow_splat.mms`,
  `glow_burst.mms` and `glow_stack.mms` build on it; the **Glow layers**
  graphics setting (`GraphicsSettings.glow.layer_scale`) resamples layered
  glows.
- Camera capture: `Camera3D.capture_target(w, h)`, `capture()`,
  `CaptureReady` and `Texture.camera(camera)` for in-scene monitors.
- `CubeCamera`: baked cube environment probes and a `cube` material input
  (box-projected reflections).
- `MaterialBase.wave_grid()` and `R.grid(x, z)` for heaving water;
  `R.lathe(profile, segments)` surfaces of revolution; `R.octagon()`.
- `T.set_rendered(bool)` switches a subtree's drawing, including its lights,
  without removing it.
- **Room depth** graphics setting (`GraphicsSettings.rooms.load_offset()` /
  `set_load_offset(n)`, -2 to +3, in the graphics panel): links added to
  every `RoomGraph`'s load distance, within the graph's new
  `min_load_distance` (default 1) and `max_load_distance`.
- `LOD { ... LOD.level(d) { ... } }` and `LodSystem`: levels are an LOD's
  children, switched by drawing, with hysteresis and nesting.
- Mirrors clip at their plane, so a wall right behind a mirror no longer
  covers the reflection.
- Ambient occlusion bakes run on worker threads (a nearest-first triangle
  BVH); batches draw without AO until their bake finishes. Damaged grid
  surfaces draw and collide intact cells as a few large boxes.
- `Geometry.box_shell` and `Geometry.bake_vertex_ao`: asynchronous geometry
  bake passes callable from MMS (axis-aligned box shells and vertex AO).
- Equal custom material definitions share one registration and pipeline.
- `TubeLight` (`TL`): a line light along its local Z, lit from the nearest
  point on its segment. Shaders on the new shared light include
  (`#include <mesh_surface_lights.glsl>`, resolved by runtime material
  compiles, the built-in shader macros and the Android build) light it as a
  tube: anime-surface, anime-triplanar and pool-tiles so far; the rest
  light it as a point at its middle.
- Legacy toon shading softens its band edges. Sky shaders no longer draw a
  black line opposite the sun on NVIDIA (NaN from `pow`).

## Paths

- `Path`: one centreline resampled by arc length, from points or from
  straight and arc segments. Scripts read frames along it (`frame(s)`,
  `frames(from, to, every)`, `closest(point)`) to build along it; the
  editor's "show paths" draws it.
- `PathConstraint`: keeps a transform on a path and moves it in the physics
  step: `go_to(s)` with braking, `run(speed)`, `hold()`, `follow(lead,
  offset)` for coupled cars, and `contacts([...])` for a body resting on two
  bogies.

## Haptics

- `HapticActuator.devices()` lists the haptic motors, one each:
  `{ index, id, name, provider, connected, hand? }`. OpenXR controllers are
  the only provider so far.
- `HapticActuator {}` is number 0; `.device_number(n)` and `.device(id)` pick
  another. `vibrate({ seconds, strength, frequency })` and `stop()` play it;
  the strongest of several vibrations on one motor is the one felt. Calls do
  nothing while the device is missing.
- The machine pistol and machine gun kick the hand that holds them.

  ```mms parse-only
  let actuator = HapticActuator.device("openxr:right") {}
  actuator.vibrate({ seconds = 0.03 strength = 0.8 })
  ```

## Performance and profiling

- Transform tree patches only the world roots that changed instead of
  rebuilding the whole tree; ancestor indexes and the collidable BVH patch
  from a shared change log.
- A per-type component index (`World::ids_of`) replaces per-frame walks over
  every component; zone observation reads movers from the collidable index.
- Physics steps move world matrices only; renderables, cameras, lights,
  skinning and BVH refits follow once after the last step. Steps are counted
  from the XR display time step, not the wall clock.
- Skinning poses each skeleton once and its primitives share one bone
  palette; glTF skinning palettes are compacted at import; glTF instances
  spawn from the document kept at first load instead of re-importing.
- `Performance.get_timings_per_frame()` (update, scripts, systems, render
  prep, recording, GPU, XR wait, counts), `Performance.save_benchmark`, and
  `Performance.request_draw_census()` (a one-off draw-call breakdown written
  to `benchmarks/`). The fps readout panel shows them and records them.
- `Performance.mark(text)` puts a moment into a performance recording (the
  log marker pad's buttons do), and `Performance.now_seconds()` is the scene
  clock.
- The hidden set of unloaded rooms is patched per change instead of rebuilt,
  and per-eye passes skip instances and materials that didn't change
  (not measured).
- `Profile.begin/end` section timing for scripts under `MITTENS_PROFILE=1`.
- Stale-handle errors name the removed component (type, label, ancestor).

## Physics, collision and destruction

- `Collidable.movement_only()` / `.support_only()`: stairs collide as fine
  rises for the capsule and drawn treads for the feet. Walking IK steps up
  and down stairs.
- Locomotion contact: the tracked view shifts until the avatar's feet (or
  knees) rest on what it stands on.
- Ray hits carry the surface normal (`RayIntersected.normal`).
- Riding carry decks (collision contexts and `Mountable.carry()` are from
  0.12.0): walking IK stands on a carried avatar's deck, searching its
  CollisionContext in the deck's frame, and the gait rides the deck's motion.
  A rider whose carry begins already sunk into the deck's floor is lifted
  onto it rather than pushed down through it.
- `Mountable.air(f32)` (0 to 1): how much of its air a carry deck takes
  along. An enclosed car (`1`) carries its air, so riders' hair and other
  secondary motion move only with their own motion; an open truck bed (`0`)
  leaves them in the wind.
- `RaycastContext.reach_zone(zone)`: raycast targets under it are kept in
  its vehicle's frame, out of the world raycast index, so a moving vehicle
  refits none of them; rays search them only when they start inside the
  reach zone. Line 1's poles and handles use one.
- Climbing holds on to a moving surface: the hand's anchor is kept in the
  held surface's frame, so a pole in a moving car can be climbed or held.
- Moving between two carry decks hands over in the same physics step, so
  walking between train cars never loses the floor.
- Presses ride with their vehicle, so buttons and sliders work on a moving
  train. `T.carrier_velocity()` reads the vehicle's velocity; bolts and
  rockets fired aboard keep it.
- Fast stick movement and rocket flight are swept against static boxes and
  meshes, so they can't pass through a wall between frames. Static spheres
  and capsules aren't swept.
- Rockets in flight, and loose or shelved rounds, blow up when shot.
- `Integrity.burns_below`: burning parts burn down to a wreck on a timer.
- Particle ragdolls (`Ragdoll`, an XPBD particle solver) for skinned
  avatars; raider deaths in Radio Morning Simple use them.
- Pickup trucks take per-wheel and bed damage; collisions under nonuniform
  scale keep sphere contacts and broad-phase bounds consistent.

## Avatars, hands and input

- `HandProxy` and `AVC.left_hand_target` / `right_hand_target`; untracked
  hands reach and point (`HandPoseDriverSimulationSystem`). Desktop players
  hold what the mouse grabs, walk under gravity and get an aim reticle.
- `PointerLock` for desktop mouse look; `HoverStart` / `HoverEnd` pointer
  events; controller drags follow the pointer ray.
- Picking up can be hold or toggle (`InputSettings.grab`), separately for
  tools (`Grabbable.tool(true)`) and other objects.
- `TOP.fit(size)` fits content into a cube; wrist slots use it.
- XR emote wheel, with facial emotes and voice visemes sent to the peer;
  `InputSettings.xr.expression_stick()` chooses when the stick opens it.
- `ViewFollow` places held controllers where your hands are in XR third
  person.
- MediaPipe body tracking (`MediaPipeTracking`), from a Python sidecar or a
  browser bridge in `tools/mediapipe`; slice 2a drives the legs in VR.
- `Env.get(name)` reads `MITTENS_*` environment variables (others read as
  `""`); scenes use `MITTENS_VIEW` (`xr` or `desktop`) to pick a view.

## Multiplayer, voice and audio

- Voice chat (`VoiceChat`, `AudioStream`): Opus over UDP between host and
  client, voice activation, push-to-talk or open, mute; host relay to other
  clients. Used in Fountain Night Multiplayer and the Radio Tower scenes
  (`InputSettings.voice.button()`; X or M). `MITTENS_VOICE_STATS=1` prints
  stats. PC only.
- Spatial audio (`AudioObserver`), `AudioClip.play_for(beats)`, and an
  explosion sound pool audible to 300 m.
- `MotionBlend` / `MotionProbe` (multiplayer motion blending, slice 1).
- Peers see each other's rockets fly (`network/shared_rockets.mms`).
- Projectiles, raiders, shields, worn items, emotes and control-room state
  replicate. UDP channels allow 256 publications and subscriptions per socket
  (was 64). Multiplayer sessions print join, wait and error diagnostics.

## Android

- The Android renderer takes `MaterialBase.splat()` and `wave_grid()`.
- `GraphicsSettings.refresh_rate` (OpenXR display refresh) and
  `GraphicsSettings.resolution.info()`; the graphics panel exposes them.
- `puppy-droid` and `dreams-of-fountains-droid` examples; launcher pins
  panel and theme.

## Examples and scenes

New: `ttc_line_1` (Line 1 from Union north to Finch: stations with their
real platform layouts, tunnels, and a three-car Toronto Rocket train you can
ride and walk through: open gangways, level boarding from the platforms,
ceiling light banks, seats, and climbable poles and handles; an engineer's
console that stops, sends or drives the train; Union's concourse, and
Bloor-Yonge's washrooms, Line 2 crossing and security room; weapons, a truck
and raider Mittens that ride the train),
`transform-fan-out` (a 3D graph of what a transform write sets off),
`subway-station`, `radio-tower`, `radio-morning`,
`radio-morning-simple`, `minimal-town` (and `minimal-town-headless`),
`interceptor-glow`, `dreams-of-fountains`, `fountain-night-multiplayer`,
`fountain-night-motion-blending`, `puppy-room`, `splats-of-dreams`,
`gaussian-splat-clouds`, `hover-glow-grid`, `emote-wheel`,
`mitten-emote-mirror`, `mediapipe-body-tracking`, `xr-controller-model`,
and the `profile-npc-skinning` and `profile-text` probes.

New asset families include plasma rifles and cannons, magazines and
shootable rounds, mountable turrets, a security control room (surveillance
cameras, monitors, a remote headset), blast doors, trains, buildings and
apartments, furniture, and NPC Mitten raiders with weapon loadouts.

`examples/pipe-demo` (`.mms` and `.rs`) is removed; `examples/query-demo.mms`
uses `query()` and checks its result.

## Tooling

- Editor scene patch: in Radio Morning, the dock's Editor item moves
  `Group {}` units with the gizmo, and **Save patch** writes the moves into a
  marked region of the scene file, keeping moves saved in earlier runs.
- `load` fails with the reason when a scene file can't be read.
- Run log: `MITTENS_RUN_LOG=1` (or a path) copies output to
  `docs/.debug/last-run.log` (Unix; off by default).
- Diagnostics: `MITTENS_COLLIDER_FULL_REFRESH=1`, `MITTENS_TRANSFORM_WALK=1`,
  `MITTENS_FLOOR_DEBUG=1`.
- The crate package excludes `.glb.textures` sidecars, ASTC textures, noise
  inputs, model previews, benchmark recordings, logs and a few unused sounds
  and textures, to stay under crates.io's 10 MiB limit.

## Known issues / not in this release

- Pickup trucks have no working suspension: the springs are only drawn, and
  the body follows the slope under it but doesn't tip going off a ledge
  ([ticket](../task/pickup-two-layer-suspension.md)).
- Haptics has no vibration patterns, no event when devices change, and no
  Bluetooth provider yet.
- The meowbyte VM is opt-in and has not replaced the tree walker; typed
  instructions and vector values are not started.
- Voice chat is PC only; it has been heard working in loopback, but
  host/client and ALVR measurements are not recorded. Android capture and
  playback are not started.
- Several features landed unbuilt on the authoring machine and are marked
  as first slices in their tickets: motion blending (slice 1), MediaPipe
  tracking (slices 1 and 2a), hand pose simulation, particle ragdolls, the
  editor scene patch and geometry bake passes.
- The Android target refresh rate and audio clip LOD landed in commits
  marked WIP.
- `examples/html-layout.mms` and `examples/ik-rest-pose-vr.mms` did not
  parse in the 2026-12-01 script audit.

## Upgrading

Use `mittens-engine = "0.13.0"` and, for standalone script hosts,
`meow-meow-script = "0.13.0"`. Cargo treats 0.13 as a new compatibility
boundary from 0.12. Replace `->` queries with `query()` / `query_all()`,
write `Type.new(args)` as `Type(args)`, remove any `|>`, and write return types as `-> Type`. Scripts importing
`laser-machine-pistol.mms` or `target_practice.mms` move to the new paths
and names. Desktop builds need cmake and a C compiler for libopus.

## Release validation

Controller vibration was tried in a headset.

`cargo test --release --workspace` on 2026-12-26 stopped at the engine's
library tests: 1759 passed, 105 failed, 43 ignored. One failure, a signal
missing from the guide, has been fixed since. Of the 105, 67 also failed just
before 0.12.0 (2026-11-29: 1482 passed, 111 failed), 17 are tests added since,
and 21 existed at 0.12.0 and weren't failing then. Eight had not failed in any
earlier recorded run: six were tests behind deliberate scene changes and have
been updated (not rerun yet), one loads a local file that isn't in the
repository, and `sakura_twilight_pickup_coasts_and_follows_an_incline` still
fails (the trucks' suspension, above). The rest have not been sorted into
regressions and tests that are out of date. The other crates' and
integration tests did not run.

The performance changes marked "not measured" have no before and after.

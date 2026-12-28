# Scripting registry module boundaries

Keep drop-receiver authoring and event payloads with Zone and grab interaction
routes in a future split. Preserve direct payload conversion and scoped event
delivery. Validate both MMS builder round trips and release-only ZoneDropped
delivery for zone and point probes.

Group Collidable constructors and builders with the Zone interaction registry.
Keep the direct component construction path and validate MMS round trips for
static, slide, and sensor collidables, including their movement-target references.

Group the AmbientOcclusion constructor/builders (added for
`docs/task/ambient-occlusion-baking.md`) with the rendering/materials family.
Validate MMS round trips for `texcoord0`, the numeric builders and debug modes.

`PathGraph` (2026-11-25) keeps its constructor, method declarations and
host methods together in `src/scripting/path_graph_api.rs`, like
`morph_api.rs`. The central registry, runtime config and host files only gained
one dispatch line each; move that module with the physics/motion family if a
split happens.

`Ragdoll` (2026-12-18, `docs/draft/particle-ragdolls.md`) keeps its
constructor, builders and host methods in
`src/scripting/component_bindings/ragdoll.rs`, like `Mirror`. The registry,
method registry and runtime config gained one dispatch line each; move it with
the avatar/rigging/tracking family. Keep direct dispatch for its methods and
fall through to shared component methods for removal and lifetime checks.
Validate builder round trips, the `frozen()`/`velocity()` readouts and respawn
through `remove_subtree()`.

Move queued Damage parsing from the host into the geometry binding with its
builder declarations. Preserve one queued impact per authored hit and avoid
temporary components or per-frame topology changes. Validate dent, blast
and ragdoll push round trips and queued dispatch.

Group AvatarControl runtime methods with the existing avatar and tracking
bindings in a future registry split. Keep solved posture readable from the
component and preserve scoped posture events. Validate getter/event agreement
and torso mount registration against both standing and crawling avatars.

Keep the XRHand positional constructor and its typed pose methods together in
the avatar/rigging/tracking family when splitting the oversized registries.
The constructor spelling migration is scoped and does not require new runtime
dispatch or per-frame work. Validate MMS construction and serialization,
rejection of the removed `.new` spelling, and representative XR scene loads.

Status: proposed follow-up. Further splits require an explicit request or approval.

## Observation

The scripting entry points remain large after grouping focused modules in
`src/scripting/registries/`:

| File | Approximate lines |
| --- | ---: |
| `src/scripting/component_registry.rs` | 4,933 |
| `src/scripting/component_method_registry.rs` | 1,774 |
| `src/scripting/runtime_config.rs` | 1,701 |

These are review signals, not automatic refactoring thresholds. The current
organization change moves existing focused modules and groups all Renderable
constructors/signatures together. It does not implement the wider proposal below.

## Proposed split

- Keep central dispatch and CE tree materialization entry points stable.
- Group constructor/builder implementations by coherent component family,
  such as rendering/materials, avatar/rigging/tracking, audio, input, and editor
  controls. Avoid one file per individual primitive or builder.
- Keep the corresponding MMS API declarations grouped at the same family level.
  Consolidate declarations where that makes ownership clearer; do not replace
  one large registry with a large number of tiny files.
- For runtime methods, separate substantial family implementations from the
  central dispatch only when their responsibility is independently useful.

Before implementation, inventory the actual functions and dependency direction,
then agree on the concrete boundaries. Moving a file does not create a new
registry mechanism; preserve current module/API relationships where practical.

## Constraints and validation

Retain direct/batched paths and typed host bindings. Do not add per-draw
allocations, dynamic dispatch, repeated pipeline/resource construction, or new
per-frame work solely to separate files. Measure if a proposed boundary changes
meaningful runtime work; directory-only moves need no performance redesign.

Compare API names, aliases, signatures, defaults, and optional argument counts
before and after. Run registry/schema checks, component roundtrips, and relevant
scene loads. Keep unrelated API migrations separate.

Current broader checks expose four failures: the marker-schema test
does not exempt `Joint`, and the legacy roundtrip helper cannot handle Animation,
Keyframe, or the current MusicNote representation. Record/fix those independently
instead of changing semantics to make a file reorganization pass.

## Note (2026-11-13)

The multiplayer `MultiplayerSession`/`MultiplayerSync` bindings were added as one family pair,
`registries/multiplayer_registry.rs` and `registries/multiplayer_runtime_config.rs`, with
single-line dispatch hooks in the central files. New families should follow
the same shape rather than growing the central registries.

## Naming review (2026-11-13)

Rename the multiplayer family and central dispatch references consistently.
This scoped rename adds no runtime work; the responsibility-based split above
remains proposed. Validate with multiplayer and documentation catalog tests.

## MMS channel integration

UDP authoring stays in a cohesive registry/config pair; central dispatch receives only routing hooks. Preserve batched/direct dispatch and avoid per-target per-frame allocations. Validate with channel MMS and avatar tests.

Instance `.from(...)` uses the same contextual member-name parser as constructor chains. No new block or factory syntax is introduced.

### Host method-family follow-up

The scoped channel slice also touches the large scripting/host.rs dispatcher.
A future responsibility split should group transform/pose/morph host methods
behind one coherent pose-data adapter, leaving handle validation, lease ownership
and operation routing in host.rs. Keep typed direct calls, shared value conversion
and existing phase gating; avoid per-operation runtime dispatch or new per-frame
allocations. Validate language tests, partial transform execution, morph ownership
and two-peer avatar tests. This proposal does not perform the split.

## Persisted network preferences

Keep the network preference schemas and host calls in a settings adapter.
Consider grouping the settings API routing into one cohesive preferences
dispatcher as more network settings are added. Keep file I/O on explicit
preference calls and preserve direct dispatch in frame callbacks. Validate
default and persisted preferences, the dock toggle, and existing calibration.

## Authored morph-animation API

Group GLTF morph read/write/clear operations in a cohesive morph API adapter,
separate from UDP authoring. Keep host.rs and runtime_config.rs dispatch-only
for this family. Resolve slots per GLTF instance and preserve direct factor
updates; no per-draw allocation or new renderer pipelines. Validate script
weights, tracker/network precedence, animation callbacks and the two-peer demo.

## Shared camera-free avatar eye calibration

The multiplayer proxy needs the same eye-origin calibration as a camera-bearing
local rig. Add a generic explicit eye_offset vec3 to AVC, preserving the existing
camera-wrapper fallback when omitted. The large AVC component/initialization and
component_registry dispatch should eventually group pose/eye calibration config,
serialization, and initialization coherently; keep direct scalar/vector math and
no per-frame allocations or dynamic dispatch. This scoped addition does not
perform the proposed split. Validate finite inputs, MMS serialization, camera
view/driver agreement, and local/proxy foot contact.

## MultiplayerSync removal

Remove the superseded automatic replication component and its lifecycle intent
from the large component registry, runtime configuration, signal routing and
SystemWorld teardown modules. Keep this a scoped deletion. Existing proposed
responsibility boundaries remain; any later split must preserve direct matches,
batched teardown and typed-channel hot paths without new allocation/dispatch.
Validate MMS rejection of the removed API, session lifecycle/messages, typed UDP
bindings and the two-peer avatar example.

Removal verification: 14 multiplayer checks pass (session lifecycle/messages,
stale rosters, removed MMS API rejection, desktop/XR configuration and two-peer
Mitten typed poses/blinks/IK), plus 25 UDP checks (1 intentionally ignored).
The session no longer stores, forwards, publishes or applies poses. Legacy v2
pose wire fields remain recognized by the codec for compatibility and codec
regressions; the live endpoint ignores them.

## Scripting test organization

Group the scene integration tests in `src/scripting/tests.rs` by feature and
keep legacy evaluator parity tests separate from configured runtime scene tests.
Reuse the existing scene setup and callback delivery helpers. Preserve the
number of scene loads and per-frame updates so the split adds no work to the
test suite or engine. Validate with the focused scene filters and the full
library suite.

## Transform operator bindings

Group TOP constructors, builders, and runtime method declarations into one
transform-operator family. Keep angle reads and writes on the typed host
dispatch path and refresh the affected transform subtree through the existing
intent. Validate constructor signatures, live angle updates, and scene
round trips after moving the family.

## XR gamepad method family (2026-11-22)

`InputXRGamepad.set_stick_mode` joined `enable`/`disable` in
`component_method_registry.rs`, while its declarations live in
`component_bindings/xr_gamepad.rs` and its builders in
`registries/xr_gamepad_registry.rs`. Move the gamepad's runtime methods next
to those declarations as one XR gamepad family, keeping the typed direct
dispatch arm and the shared argument conversion. Validate the live
locomotion gate test, stick-mode parsing errors, and the Sakura Twilight
input settings scene test. This note does not perform the split.

Keep the flight-speed override with the XR gamepad permission intent when
splitting the ECS signal and mutation files. Preserve native movement math
and the existing equipment-event updates. Verify default and boosted flight
speed, walking speed, and live equipment changes during flight.

When moving Text construction and methods, keep font size and SDF mode in the
same handler. Validate MMS round trips and ensure generated glyphs share the
same material instance after loading.

## Material base registration

Move the material-base constructors out of `configured_registry.rs` beside
material-definition dispatch. Keep the fixed vertex-stage selection in the
renderer and validate constructor and serialization round trips, program
reuse, and rejection of unsupported geometry on each renderer.

## Light methods

Move the live setters for ambient, directional and point lights together
with their runtime signatures. Preserve direct host dispatch and the existing
light refresh intent. Check that a fading point light updates its existing
visual entry and uploads through the shared light buffer without adding lights
or reallocating the material pipeline.

## Static geometry bake bindings

Keep the `Geometry` table, option decoding, and async job submission together
outside the central `host.rs` dispatcher. Move the small bake-service hook out
of `World` with other world-owned simulation services when splitting the ECS
storage file. Preserve direct host dispatch, owner-scoped completion events,
and existing renderer mesh upload and draw batching. Validate standalone MMS
calls, job replacement, and station uploads on desktop and XR.

## Effect methods

Move tube-trail and particle effect option parsing into their effect binding
family. Keep the direct native intent dispatch and configure trails only on
emission changes. Verify invalid options, both rocket flight profiles, and
that trail updates retain their existing allocation and callback counts.

## Actor family (2026-11-30)

`Actor`, `Player` and `Agent` keep construction, builders and methods in
`registries/actor_registry.rs` and their vocabulary in
`registries/actor_runtime_config.rs`. The central files only gained one arm
each (`create_component`, `apply_call`, the runtime-config match and the typed
host dispatch in `host.rs`). Later actor methods belong in those two files.
## Input choice settings (2026-12-19)

`InputSettings.xr.expression_stick` and `InputSettings.voice.button` share
one handler (`invoke_input_choice` in `input_settings_api.rs`); host.rs
gained two dispatch arms and `runtime_bindings.rs` four API variants. Move
them with the rest of the input settings family when host.rs is split.

## Graphics settings dispatch

If `graphics_settings_api.rs` grows further, group argument validation and
setting dispatch by feature while retaining the single settings service. Keep
an MMS getter synchronous with its setter and preserve the changed event
that keeps multiple panels in sync. Test scene reset and panel rebuilds.

## Audio clip construction

Group file-backed and LOD-backed `AudioClip` construction and serialization
with the audio registry family. Keep constructor dispatch direct. Validate
MMS round trips and the existing clip and animation scheduling tests.

`TubeLight` (2026-12-22, `docs/task/tube-lights.md`) sits with the other
lights: a constructor and builder branch in `component_registry.rs` and the
shared light block in `runtime_config.rs` (`length` beside spot's
`angle`/`penumbra`). Move the four light types together into a lighting
family module if a split happens. Validate builder round trips
(`intensity`, `distance`, `length`, `color`).

Component short names (`T`, `R`, `PL`, `SL`, `TL`, ...) moved out of the
MMS crate (2026-12-22) into `src/scripting/component_shortforms.rs`: one
table that the alias registration (`runtime_component_common.rs`) and
`resolve_type_name` share. The crate names no components.

Keep Path and PathConstraint constructor and method signatures together in
a path family registry. Keep direct dispatch for signed train velocity
reads and corrections. Verify that playback and script-driven reversal
preserve the path update cadence and component method types.

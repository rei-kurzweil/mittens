# Avatar third-person camera for posture diagnostics

AvatarControl can publish a third-person view for its attached Camera3D and
CameraXR. The view starts at an offset from the movement root and follows that
root in world space. CameraXR applies live headset motion and stereo eye
separation relative to the headset pose when third person starts. The tracking
frame, collision capsule, hand rays in XR, and network pose samples keep their
existing inputs.

## Sakura Twilight

Open Humanoid from the Panels dock and use Third person camera. V on desktop
and Y on the left XR controller switch the same setting. Set
`start_in_third_person` at the top of the scene to start there. The setting
follows the local player through avatar changes.

In Input settings, **Orbit in third person** is the default right-stick mode.
**Turn player** turns about the headset, and **Off** leaves the stick to scene
scripts. Scripts can author `InputXRGamepad.stick_mode("orbit" | "turn" | "strafe")`
or set the mode at runtime. `"default"` inherits the session setting. When
the right stick is the rig's only available movement stick, it keeps movement.

Launch with `CAT_DEBUG_BODY_SOLVER=1` and compare the local avatar alone with the same
avatar observed from a second peer. Try standing, kneeling, crawling, and
standing again on the roof and at street level. Check the solver's mode, head
height, floor height, and lower-body status when the knees bend backward or a
transition stalls. Start with the same avatar at its default height, then
repeat with a desired-height override on the tracked player.

Sakura transmits root, head, and hand poses, model choice, desired height, and
flight state. Each peer evaluates the automatic posture thresholds against its
own retained floor and scaled standing height.
Entry is below 42% of standing head height, or below 55% if crouch is limited.
Exit is above 60%. The minimum dwell is 0.4 seconds. Without a retained floor,
the solver holds its current mode. If a fresh support sample is unavailable,
it can still use a previously acquired floor. The grass tiles are visuals
over a separate static ground collider.

The offline Lumae rooftop fixture enters horizontal at authored head-target
heights of 0.6 and 0.7 m above the roof. At 0.8 and 0.9 m it stays vertical,
reports `NoSupport` for the lower body, and puts the knees below the roof
despite retaining the roof height. This reproduces a stalled transition
without network traffic. A second offline case reproduces a knee about 8 cm
above its hip while already horizontal, by moving the root and lowering the
head. The lower-body solve now caps knee lift against hip height, derives the
ankle from the reachable knee, and checks planted support at the solved knee.

## Source boundaries

- A future split of `input_xr_gamepad_system.rs` should separate axis and
  button event publication from built-in locomotion and active-view routing.
  Keep one pass over registered inputs, preserve the single camera update per
  frame, and validate mounted controls, one-controller fallback, and script
  events alongside walking, turning, and orbiting. Group jump and flight test
  cases separately from stick routing cases while sharing the XR fixture.
- Keep session preference handoff with the XR input phase in
  `system_world_update.rs`. A future split can extract that phase with its
  existing queue flush boundaries and CPU timings. Keep the preference a
  single read per frame and validate external XR frame submission as well as
  the native update path.
- A future split of `component_method_registry.rs` should group input
  component methods with their builders. Keep direct typed dispatch and
  validate MMS method calls, including setting and clearing stick overrides.
- If `sakura_twilight_tests.rs` grows, group dock and settings interaction
  checks separately from vehicle and city checks. Load each scene once per
  fixture and retain both desktop and XR coverage.
- Keep movement-root framing with AvatarControl. If its component and MMS
  registries need further growth, split authored options and their bindings by
  component family, preserving the current direct dispatch.
- Keep XR eye projection in the projection module. A future split of
  `openxr_system.rs` should keep frame acquisition and submission together
  and move tracking and render camera publication behind their existing
  interfaces. Keep stage and world pose conversions explicit.
- A future split of `camera_system.rs` should separate window view publication
  from camera selection and lifetime. Retain transform-driven publication and
  reuse the cached projection when only the avatar view moves.
- Keep the rooftop player prefab responsible for local view state across avatar
  replacements. As the prefab and scene grow, extract their multiplayer and
  avatar-loading responsibilities into cohesive modules. Keep panel controls
  synchronized on change and rebuild them from the current state when opened.
  Keep per-rig spring and equipment placement with the avatar presets.
  Check crown attachment and release when the head bone is spliced out
  of the model hierarchy during avatar control.
- Keep controller visuals below the single tracked transform for each hand.
  Preserve the pointer pose and unit-scale IK driver across avatar swaps.
  Validate with synthetic XR aim and grip samples and a hinged grab.

Keep per-frame work limited to the active view. Avoid scanning the component
tree, adding collision queries, changing render passes, or introducing new
per-eye allocations. Validate desktop toggling while stationary, world-space
follow, XR stereo and headset motion, and existing tracking and lower-body tests.

## Proposed: a head-carried XR third person (2026-12-03, not started)

Reported on device: in XR the view doesn't follow you. Today the camera sits
behind the movement root's yaw (which only stick turning changes) and
applies headset motion relative to the head pose at entry
(`xr_camera_projection.rs`), so turning your head spins the view in place
instead of carrying the camera round with you; the avatar's head didn't
seem to turn with it either. It was also reported as unreachable until the
Input settings stick mode was changed, rather than from the button (scenes
bind left Y; `InputXRGamepad.hand` filters button events by hand, a likely
suspect to check first).

Wanted: behind and above you by default, carried by the headset: turn in
XR and the camera turns with you, offset a little from the headset in
translation and rotation.

Proposal: with H the tracked head's world frame and its yaw psi,

    world_from_camera = T(head) * R_orbit * T(o) * T(-head) * H
    o = R_y(psi) * [shoulder, 0, distance]
    R_orbit = R_y(orbit_yaw) * R_right(orbit_pitch)

applied to the whole stage (`world_from_stage`), so both eyes keep their
OpenXR offsets and head rotation stays one-to-one (no added rotation lag).
The camera swings round the head as you yaw; orbit_pitch defaults to about
0.3 rad (raised, looking down at you), distance about 2.2 player heights,
shortened by the existing sphere sweep (`unblocked_distance`). Orbit yaw
and pitch become offsets from the head rather than world angles.

Controls (to decide): orbit yaw and pitch on the right stick (as now);
shoulder left/right and zoom need a modifier (e.g. hold right grip: stick
X shifts the shoulder, Y zooms) or desktop keys. Persist the offsets with
the input settings (input-settings.json, saved since 2026-12-03).

Validate: turning in place keeps the avatar framed; stereo and headset
translation stay correct; walls pull the camera in; the desktop
third-person view is unchanged; toggling on the button works without
touching Input settings.

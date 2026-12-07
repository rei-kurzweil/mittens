# MediaPipe body tracking: sidecar, native receiver and XR fusion

Date: 2026-12-06
Status: slice 1 (sidecar, install, native receive/filter/calibrate, debug
figure, MMS component) written, unbuilt here. Slice 2a (webcam legs under the
XR-driven pelvis, `MediaPipeTracking.legs(true)` on an AVC) written, unbuilt
here; see "Slice 2a" below. Pelvis blend and pelvis yaw (items 1-2) remain.

Parents: [avatar tracking components](avatar-tracking-components-and-mediapipe.md),
[optional MediaPipe bridge](optional-mediapipe-tracking-bridge.md). Usage:
[how-to](../how_to/mediapipe-body-tracking.md).

## Slice 1: what exists

- `tools/mediapipe/`: `install.sh` (venv, pinned-range wheels, models),
  `run.sh`, `pose_sidecar.py` (Pose Landmarker only, LIVE_STREAM, or
  `--synthetic`), `mchn.py` (typed-channel v1 publisher, standard library),
  `body_channel.py` (the record), `test_mchn.py` (protocol tests that play the
  engine side; `python3 tools/mediapipe/test_mchn.py`).
- Wire: one `mediapipe.body.v1` record per camera frame on the existing typed
  channel protocol: 17 vec4 landmarks (xyz metres around the hips, Y up, +Z
  toward the camera; w = visibility) plus `age_ms` (capture to send). 69 lanes,
  276 payload bytes, one datagram. Reusing the channel protocol gives sequence
  ordering, restart epochs, schema mismatch detection and timeouts for free.
- `MediaPipeTrackingSystem` (`src/engine/ecs/system/mediapipe_tracking_system.rs`)
  owns one native `ChannelSocket` per component on the shared `UdpSystem`, and
  runs right after `udp_channels` and before avatar control and IK. Per camera
  sample it decodes into fixed storage and updates a One Euro filter per
  landmark; per rendered frame it extrapolates by the time since receipt (plus
  optional `prediction_ms`, capped at 100 ms), applies the calibrated facing and
  floor, and publishes `BodyPose` via `pose(id)`. No MMS dispatch, no per-frame
  allocation. `debug(true)` draws a stick figure with the IK debug beams.
- `MediaPipeTracking` MMS component: configuration plus `calibrate()`,
  `tracking()`, `calibrated()`, `latency_ms()`.

Nothing writes bones yet. The existing `MediaPipeEyeTracking` placeholder is
untouched; this component does not start face inference.

Large-file note: one-line registrations were added to `component_registry.rs`,
`component_method_registry.rs`, `runtime_config.rs`, `system_world.rs` and
`system_world_update.rs`; their splits are already proposed in
[mms-registration-module-split](mms-registration-module-split.md),
[scripting-registry-module-boundaries](scripting-registry-module-boundaries.md)
and [system-world-module-split](system-world-module-split.md). The new code
lives in its own modules.

### Validation for slice 1

1. `cargo test --lib mediapipe_tracking` (layout, mirroring, calibration,
   filter) and the documentation catalog tests.
2. `tools/mediapipe/run.sh --synthetic` with
   `examples/mediapipe-body-tracking.mms`: the figure waves and marches.
3. Webcam: stand back so the whole body is visible; check the figure's sides
   (blue = left), press C, and compare `--preview` age with perceived lag at
   30 vs 60 fps and `--model lite` vs `full`.

## Slice 2: fusing with XR (headset authority, webcam below the waist)

Goal: the headset stays the authority for head position and orientation and,
via the existing head-driven body constraint, for where the body is. Controllers
keep the hands. The webcam contributes what XR cannot see: hips, legs and feet.

MediaPipe's coordinates are relative to the hips, and the camera's frame is
unknown to XR. Only shape is taken from the webcam, never absolute position.

1. **Pelvis position: XR, nudged by the webcam.** The head constraint already
   solves the pelvis from the HMD within its limits. The webcam gives the
   head-to-hips vector (nose/shoulder midpoint to hip midpoint), rotated by the
   calibrated yaw. A webcam pelvis estimate is `hmd_head - that vector * scale`.
   Blend it into the constraint's pelvis with a weight (default about 0.5), then
   clamp to the same limits the constraint uses (torso length, lean, max
   distance from the head-only solution). Crouches and hip shifts then come
   through without the pelvis wandering away from the head. Low hip visibility
   fades the weight to zero.
2. **Pelvis yaw: blended.** The hip line gives true pelvis yaw independent of
   head turns. Blend with the existing head-follow yaw and clamp to a range
   around the head yaw (about ±60°).
3. **Torso, neck, head, arms: unchanged.** HMD, body constraint, controllers
   and arm IK as today. That is the `LowerBodyTracking` mask from the parent
   design.
4. **Legs: webcam only.** Foot targets are `pelvis + yaw * (foot - hip_mid) *
   leg_scale` from the webcam; knee directions come from the webcam knees. They
   replace the walking/stepping goals in `LowerBodyIkSystem` while tracking,
   through a new external-goal input (the only writer of legs stays that
   system). A foot that is near the floor and barely moving is pinned to the
   support surface (no sliding or sinking from scale error). A leg whose
   landmarks fall below the visibility threshold fades back to the walking
   policy.
5. **Calibration, XR-aware.** Stand naturally, facing forward, then
   `calibrate()`. Record the yaw that aligns the webcam hip forward with the
   HMD's forward (camera frame to XR world, not just to the camera), the
   webcam leg length against the avatar's leg length (`leg_scale`), and the
   head-to-hips length for the pelvis blend.
6. **Latency.** The HMD is close to zero latency and the webcam 40–80 ms.
   Anchoring legs at the XR-driven pelvis means only leg shape lags, not the
   body's position, so walking in place and turning stay coherent. No attempt
   to delay the HMD to match.

### Slice 2a: what exists

`lower_body/tracked.rs` builds both foot goals from one sample: the camera's
pelvis frame (hip line) and the avatar's (its hip joints under the live,
XR-driven pelvis) make the mapping yaw-free, so no camera-to-XR calibration
is needed. Goals: hip-to-sole vectors scaled by the leg-length ratio (smoothed),
planted soles snapped to the support under the rest sole, lifted ones at
support + lift. Knee poles from the camera knee's offset from the hip-ankle
line; foot yaw from heel to toe. `solve_frame` skips the gait while tracked,
blends goals by a 0.25 s fade, uses the tracked poles past half weight, and
reports Planted/Swing phases (so locomotion contact still measures planted
feet). `LowerBodyIkSystem::sync_tracking` copies the pose from the AVC's
`MediaPipeTracking.legs(true)` child just before its tick. Kneeling and error
states reset the fade. Example: `examples/dreams-of-fountains.mms` with `webcam_legs = true` (rooftop_player's `mediapipe_legs` option). The lower-body IK needs `crouch_sole_offsets` on the AVC, or it stops at `NeedsSoleCalibration` before any leg goal; the system logs that, and logs when webcam legs engage or are lost. Tests in
`tracked.rs` cover placement under a turned avatar, stepping and the fade-out.

Not yet: pelvis blend (item 1), pelvis yaw from the hips (item 2), XR-aware
calibration (item 5; legs don't need it), a generic `LowerBodyTracking` name
(the flag lives on `MediaPipeTracking` for now).

Engine work remaining: `LowerBodyTracking` component on AVC (source = a
`MediaPipeTracking` component), external foot/knee goals in `LowerBodyIkSystem`,
a pelvis blend input on the head/body constraint with clamping, and the
XR-aware calibration. Validate with synthetic replay (fixed poses produce
expected foot targets and bounded pelvis offsets), loss/recovery fades, and on
the Focus 3 with the webcam streaming over LAN.

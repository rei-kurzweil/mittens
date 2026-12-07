# MediaPipe body tracking

Webcam body tracking through a local Python sidecar. The sidecar runs only
MediaPipe's Pose Landmarker (no face or hand models, for latency) and sends one
UDP datagram per camera frame. The engine receives it natively; no MMS code runs
per sample. Design and next steps: [the ticket](../task/mediapipe-body-tracking-first-slice.md).

## Setup

Two interchangeable trackers send the same channel from the same address, so
scenes work unchanged with either:

```sh
# Native Python (needs a CPU with AES-NI for current MediaPipe wheels)
tools/mediapipe/install.sh        # venv in tools/mediapipe/.venv + pose models
tools/mediapipe/run.sh            # webcam 0 -> 127.0.0.1:7300

# Browser (WebAssembly on the CPU; any python3, no MediaPipe wheel)
tools/mediapipe/install-web.sh    # tasks-vision bundle in web/vendor + pose models
tools/mediapipe/run-web.sh        # bridge on :7380, opens the page; allow the camera

cargo run --release -- load examples/mediapipe-body-tracking.mms
```

The browser page shows tracked/sent fps and frame age. Keep its window visible:
browsers slow down minimized pages. Page options go in `PAGE_QUERY`, e.g.
`PAGE_QUERY="model=full&camera=1" tools/mediapipe/run-web.sh` (`gpu=1`
switches to the GPU delegate, `fps=30`, `preview=0`).

MediaPipe has wheels for a limited range of Python versions, which often lags
the newest release. The install script prefers python3.12/3.11/3.10, then
uv (fetching 3.12), then python3. Set `MEDIAPIPE_PYTHON` to choose one.

Useful sidecar options (`run.sh --help`):

| Option | Use |
| --- | --- |
| `--synthetic` | Moving test figure; no camera or MediaPipe needed |
| `--model lite/full/heavy` | Accuracy vs. speed; `lite` is the default |
| `--fps 60` | Ask the camera for 60 fps (MJPG); halves capture wait |
| `--preview` | Camera window with landmarks and per-frame age |
| `--mirror-input` | The camera itself delivers mirrored frames |
| `--engine IP:PORT --bind IP:PORT` | Send to another machine (e.g. a headset on the LAN); `run-web.sh` takes these too |

## MMS

```mms parse-only
T {
    MediaPipeTracking.on()          // listen 127.0.0.1:7300
        .from("127.0.0.1:7301")     // the sidecar's --bind address
        .mirror(false)              // true: mirror-image mapping
        .scale(1.0)
        .smoothing(1.5, 0.5)        // One Euro min cutoff (Hz), speed coefficient
        .prediction_ms(0.0)         // extra lead beyond the current frame
        .debug(true)                // stick figure
}
```

`MediaPipeTracking.listen("0.0.0.0:7300")` binds another address. Runtime
methods: `calibrate()`, `tracking()`, `calibrated()`, `latency_ms()` (capture
to send in the sidecar).

The tracked pose is in the space of the nearest Transform at or above the
component: body left is +X, forward +Z, floor at y = 0 below the hips.

## Driving an avatar's legs in VR

Easiest: `examples/dreams-of-fountains.mms` with `let webcam_legs = true` at
the top. It passes `mediapipe_legs = "127.0.0.1:7301"` to `make_rooftop_player`,
which adds the component to the local player's AVC. By hand, put it directly
under an AVC that has `crouch_sole_offsets` (leg IK needs sole calibration):

```mms parse-only
AVC {
    MediaPipeTracking.on().from("127.0.0.1:7301").legs(true)
}
```

The engine logs `[LowerBodyIK] webcam legs engaged` when the camera takes over
(all of both legs visible), `… lost` when it hands back, and `… requested but
leg IK is <status>` when the leg IK itself can't run.

The headset and controllers keep head, torso, arms and where the body is.
The webcam supplies only the legs' shape: each foot target is your
hip-to-sole vector, turned from the camera's pelvis frame into the avatar's
and scaled by the avatar/you leg-length ratio, hung off the avatar's own hip
joint. A sole within 4 cm of the tracked floor is planted on the support under
it. The existing two-bone leg solver bends the knee toward your knee's
direction, so bone lengths never stretch. Walking IK steps aside while
tracked and fades back in within 0.25 s when the legs leave the view. No
calibration is needed for the legs, and `mirror` must stay off.

## Calibration

MediaPipe needs no room or camera calibration; it estimates metric 3D
landmarks around your hips from each frame. Calibration maps you onto the
scene: stand naturally, facing the direction that should be forward, and call
`calibrate()`. It records your facing relative to the camera and the floor
height below your hips. Before calibrating, the pose assumes you face the
camera and takes the floor from your lowest visible foot each frame.

## Latency

Most latency is the camera: exposure plus waiting for the next frame (17 ms at
60 fps, 33 ms at 30). Inference with the lite model is a few milliseconds on a
desktop CPU. The engine filters each sample once and extrapolates it to every
rendered frame, so motion stays smooth at 90 Hz from a 30–60 Hz camera without
adding a frame of delay.

// mediapipe-body-tracking.mms: webcam body tracking from the MediaPipe sidecar,
// drawn as a stick figure (blue = your left, orange = your right).
//
//   tools/mediapipe/install.sh          (once; or install-web.sh for the browser)
//   tools/mediapipe/run.sh              (or run-web.sh; or run.sh --synthetic)
//   cargo run --release -- load examples/mediapipe-body-tracking.mms
//
// Stand in view of the camera, face where you want "forward" to be, and press
// C to calibrate facing and floor height. Before calibrating, the figure
// assumes you face the camera and finds the floor from your feet each frame.
RendererSettings { window_size(1100, 760) }
BGC.rgba(0.12, 0.12, 0.14, 1.0) {}
AL.rgb(0.5, 0.5, 0.55)

I {
    speed(1.0)
    InputTransformMode.forward_z() {
        roll_axis_y()
        fps_rotation()
    }
    T.position(0.0, 1.1, 3.2) {
        C3D {
            Pointer {}
        }
    }
}

T.position(0.0, -0.01, 0.0).scale(3.0, 0.02, 3.0) {
    name = "floor"
    R.cube() { C.rgba(0.22, 0.23, 0.26, 1.0) }
}

let tracker = MediaPipeTracking.on().from("127.0.0.1:7301").debug(true)
T.position(0.0, 0.0, 0.0) {
    name = "tracked_body"
    tracker
}

let status = Text {
    "Waiting for the sidecar (tools/mediapipe/run.sh)"
    C.rgba(0.9, 0.9, 0.92, 1.0)
}
T.position(-1.6, 2.1, 0.0).scale(0.09, 0.09, 0.09) {
    status
}

let shown = { tracking = false, calibrated = false }
on_global("FrameTick", fn(event) {
    let tracking = tracker.tracking()
    let calibrated = tracker.calibrated()
    if tracking == shown.tracking && calibrated == shown.calibrated {
        return
    }
    shown.tracking = tracking
    shown.calibrated = calibrated
    let line = "Waiting for the sidecar (tools/mediapipe/run.sh)"
    if tracking {
        line = "Tracking. Press C to calibrate"
        if calibrated {
            line = "Tracking (calibrated). Press C to recalibrate"
        }
    }
    status.set_text(line)
})

on_global("KeyDown", fn(event) {
    if event.code == "KeyC" {
        tracker.calibrate()
    }
})

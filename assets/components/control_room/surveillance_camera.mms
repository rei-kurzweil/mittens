import { anime_surface } from "../materials/anime_surface.mms"

// A ceiling-mounted surveillance camera on a pan/tilt mount. The origin is
// on the ceiling; the mount hangs below it and the lens looks along the
// mount's -Z (yaw and pitch from options turn it).
//
// It carries two cameras at the lens:
//   feed  a capture-target Camera3D: renders only when captured, into its
//         own texture (monitors sample it with Texture.camera(feed));
//   view  a CameraXR, off until someone looks through it (camera_scope
//         makes it the active headset camera, then hands back).
//
// options (all optional): name, label, yaw, pitch (radians; pitch negative
// looks down), fov (degrees, 70), resolution ([512, 288]).
// Returns { root, feed, view, label, aim(yaw, pitch), turn(dyaw, dpitch),
// angles() }.
let PITCH_LIMIT = 1.2

export fn surveillance_camera(options) {
    let name = "surveillance_camera"
    let label = "Camera"
    let yaw = 0.0
    let pitch = -0.4
    let fov = 70.0
    let resolution = [512, 288]
    if options {
        if options["name"] != null { name = options.name }
        if options["label"] != null { label = options.label }
        if options["yaw"] != null { yaw = options.yaw }
        if options["pitch"] != null { pitch = options.pitch }
        if options["fov"] != null { fov = options.fov }
        if options["resolution"] != null { resolution = options.resolution }
    }
    let material = anime_surface()
    let feed = C3D.capture_target(resolution[0], resolution[1]) { name = name + "_feed" fov(fov) near(0.05) far(200.0) }
    let view = CXR.enabled(false) { name = name + "_view" far(200.0) }
    let tilt = T.rotation(pitch, 0.0, 0.0) {
        name = name + "_tilt"
        Raycastable.disabled()
        T.scale(0.12, 0.1, 0.2) { R.cube() { material C.rgba(0.88, 0.89, 0.9, 1.0) } }
        // The lens: a short cylinder along -Z (R.cylinder runs up +Y).
        T.position(0.0, 0.0, -0.1).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.07, 0.04, 0.07) {
            R.cylinder() { material C.rgba(0.08, 0.08, 0.1, 1.0) }
        }
        T.position(0.0, 0.0, -0.15) { feed view }
    }
    let pan = T.position(0.0, -0.16, 0.0).rotation(0.0, yaw, 0.0) {
        name = name + "_pan"
        tilt
    }
    let root = T {
        name = name
        Raycastable.disabled()
        T.position(0.0, -0.01, 0.0).scale(0.14, 0.02, 0.14) { R.cube() { material C.rgba(0.88, 0.89, 0.9, 1.0) } }
        T.position(0.0, -0.08, 0.0).scale(0.03, 0.14, 0.03) { R.cube() { material C.rgba(0.5, 0.51, 0.53, 1.0) } }
        pan
    }
    let angles = { yaw = yaw pitch = pitch }
    fn aim(next_yaw, next_pitch) {
        angles.yaw = next_yaw
        angles.pitch = Math.clamp(next_pitch, -PITCH_LIMIT, PITCH_LIMIT)
        pan.update_transform([0.0, -0.16, 0.0], [0.0, angles.yaw, 0.0], [1.0, 1.0, 1.0])
        tilt.update_transform([0.0, 0.0, 0.0], [angles.pitch, 0.0, 0.0], [1.0, 1.0, 1.0])
    }
    return {
        root = root feed = feed view = view label = label aim = aim
        turn = fn(dyaw, dpitch) { aim(angles.yaw + dyaw, angles.pitch + dpitch) }
        angles = fn() { return { yaw = angles.yaw pitch = angles.pitch } }
    }
}

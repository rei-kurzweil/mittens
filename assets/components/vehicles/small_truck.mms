import { ship_box } from "../ship_parts.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { surveillance_camera } from "../control_room/surveillance_camera.mms"

// A small armed truck (an "attack drone", docs/task/subway-attack-drones.md):
// about 1 m wide and 1.9 m long, front toward -Z, a cab and an open bed
// with a gantry over it, and on the gantry a surveillance camera's turret
// head with its machine pistol, hanging as it does from a ceiling. It
// drives itself through the native drive (Acceleration.drive, four bound
// wheels) and rides on two sliding spheres under gravity; rocket blasts
// push it (Blastable). Procedural boxes, no model, so several are cheap.
//
// options (all optional): name, color, position, yaw, max_speed (m/s, 3),
// and the turret's: targets() ({ point, kind } entries), in_area(point),
// on_shot(entry), on_sighting(), on_hit(hit), gun ("pistol").
// Returns { root (the Velocity: place and attach it), body, turret (the
// surveillance_camera), set_control_input({ throttle steering brake }),
// set_armed(on), set_scanning(on), dispose() }.
let WIDTH = 1.0
let LENGTH = 1.9
let WHEEL_RADIUS = 0.17
let WHEEL_WIDTH = 0.12
// Wheel hubs: [corner, x, z]. Front wheels steer.
let WHEELS = [["fl", -0.52, -0.62], ["fr", 0.52, -0.62], ["rl", -0.52, 0.62], ["rr", 0.52, 0.62]]
// The gantry's top, where the turret hangs (its rod and head come down
// about 0.35 m): high enough that the camera sees over the cab (0.9 m).
let GANTRY_TOP = 1.8
let GANTRY_Z = 0.42

export fn small_truck(options) {
    if !options { options = {} }
    let name = "small_truck"
    let color = [0.32, 0.42, 0.52]
    let max_speed = 3.0
    if options["name"] != null { name = options.name }
    if options["color"] != null { color = options.color }
    if options["max_speed"] != null { max_speed = options.max_speed }
    let dark = [0.12, 0.13, 0.14]
    let steel = [0.55, 0.57, 0.60]
    let drive = Acceleration.drive().max_speed(max_speed) { name = name + "_drive" }

    // Wheels: steering (about Y, front only) over spin (about X), as the
    // native drive turns them.
    let wheel_parts = []
    let wheel_frames = []
    for spec in WHEELS {
        let spin = T {
            name = name + "_wheel_spin_" + spec[0]
            // R.cylinder runs up +Y from its origin: laid along X, centred.
            T.position(-WHEEL_WIDTH / 2.0, 0.0, 0.0).rotation(0.0, 0.0, -Math.pi / 2.0).scale(2.0 * WHEEL_RADIUS, WHEEL_WIDTH, 2.0 * WHEEL_RADIUS) {
                R.cylinder() { C.rgba(dark[0], dark[1], dark[2], 1.0) }
            }
        }
        let steering = T { name = name + "_wheel_steer_" + spec[0] spin }
        wheel_frames.push({ steering = steering spin = spin front = spec[0] == "fl" || spec[0] == "fr" })
        wheel_parts.push(T.position(spec[1], WHEEL_RADIUS, spec[2]) { steering })
    }

    let turret = surveillance_camera({
        name = name + "_turret" label = name yaw = 0.0 pitch = -0.25 gun = "pistol"
        targets = options["targets"] in_area = options["in_area"] on_shot = options["on_shot"]
        on_sighting = options["on_sighting"] on_hit = options["on_hit"]
    })

    let body = T {
        name = name + "_body"
        T {
            name = name + "_shell"
            Raycastable.disabled()
            CombineMesh.keep_transforms() {
                anime_surface()
                // Chassis, hood, cab, the bed's floor and walls.
                ship_box([0.0, 0.30, 0.0], [WIDTH, 0.14, LENGTH], color)
                ship_box([0.0, 0.46, -0.78], [WIDTH, 0.20, 0.34], color)
                ship_box([0.0, 0.62, -0.38], [WIDTH * 0.94, 0.48, 0.48], color)
                ship_box([0.0, 0.88, -0.38], [WIDTH * 0.9, 0.04, 0.5], dark)
                ship_box([0.0, 0.40, 0.45], [WIDTH, 0.06, 0.95], dark)
                for side in [-1.0, 1.0] {
                    ship_box([side * (WIDTH / 2.0 - 0.025), 0.52, 0.45], [0.05, 0.20, 0.95], color)
                    // The gantry's posts either side of the bed.
                    ship_box([side * 0.34, (0.43 + GANTRY_TOP) / 2.0, GANTRY_Z], [0.04, GANTRY_TOP - 0.43, 0.04], steel)
                }
                ship_box([0.0, 0.52, 0.905], [WIDTH, 0.20, 0.05], color)
                ship_box([0.0, GANTRY_TOP, GANTRY_Z], [0.72, 0.04, 0.06], steel)
                // A dark windscreen and headlights.
                ship_box([0.0, 0.70, -0.625], [WIDTH * 0.86, 0.26, 0.02], dark)
                for side in [-1.0, 1.0] {
                    ship_box([side * 0.34, 0.46, -0.955], [0.16, 0.08, 0.02], [1.0, 0.95, 0.80])
                }
            }
            for part in wheel_parts { part }
        }
        T.position(0.0, GANTRY_TOP - 0.02, GANTRY_Z) { turret.root }
    }
    // Contact: two spheres under the chassis, correcting the body.
    let sliders = T {
        name = name + "_sliders"
        for z in [-0.45, 0.45] {
            T.position(0.0, 0.42, z) {
                Zone.sphere(0.42) { name = name + "_slide" Collidable.slide().movement_target(body) {} }
            }
        }
    }
    body.attach(sliders)
    let motion = Velocity.rotation_basis(body) {
        name = name + "_velocity"
        body
        Blastable.mass(0.6).spin(0.4) { name = name + "_blastable" }
        Gravity.enabled(true) { name = name + "_gravity" }
        drive
    }
    for wheel in wheel_frames { drive.bind_wheel(wheel.steering, wheel.spin, WHEEL_RADIUS, wheel.front) }
    if options["position"] {
        let p = options.position
        let yaw = 0.0
        if options["yaw"] != null { yaw = options.yaw }
        body.update_transform(p, [0.0, yaw, 0.0])
    }

    // Logged as the throttle starts and stops: whether it's on the ground
    // (the native drive only pushes while grounded) and how far it went.
    let drive_log = { moving = false from = null }
    fn log_drive(throttle) {
        let moving = throttle != 0.0
        if moving == drive_log.moving { return }
        drive_log.moving = moving
        let at = body.world_trs().translation
        if moving {
            drive_log.from = at
            let ground = "airborne (no drive)"
            if motion.grounded() { ground = "grounded" }
            print("[small_truck] " + name + " throttle " + throttle + ", " + ground)
            return
        }
        if drive_log.from {
            let d = [at[0] - drive_log.from[0], at[2] - drive_log.from[2]]
            print("[small_truck] " + name + " stopped after " + Math.sqrt(d[0] * d[0] + d[1] * d[1]) + " m")
        }
    }
    fn set_control_input(input) {
        let throttle = 0.0 let steering = 0.0 let brake = false
        if input["throttle"] != null { throttle = Math.clamp(input.throttle, -1.0, 1.0) }
        if input["steering"] != null { steering = Math.clamp(input.steering, -1.0, 1.0) }
        if input["brake"] != null { brake = input.brake == true }
        log_drive(throttle)
        drive.set_drive(throttle, steering, brake)
    }
    return {
        root = motion body = body turret = turret set_control_input = set_control_input
        set_armed = turret.set_armed set_scanning = turret.set_scanning
        dispose = fn() { turret.dispose() }
    }
}

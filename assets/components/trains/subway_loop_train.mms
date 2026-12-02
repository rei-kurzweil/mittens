import { subway_car } from "./subway_car.mms"

// A subway train going round a circular track and stopping at a station.
//
// The cars hang off a pivot at the circle's centre (as twilight_rooftop's
// train) whose Velocity yaws it, so riders on the cars' carry decks move
// with them. Each frame the controller sets the yaw rate from the train's
// speed along the track: cruising, braking evenly to a stop with the
// train's middle at stop_angle, waiting dwell seconds, then pulling away.
//
// options:
//   name, radius (m), rail_y (rail tops), cars (2), direction (1 turns the
//   yaw up, -1 down), speed (cruising m/s, 9), stop_angle (yaw of the
//   station's middle), dwell (s, 12), start_angle (yaw to begin at;
//   default the stop, so it begins standing at the platform)
// Returns { root, pivot, motion }; attach root.
let ACCELERATION = 1.1
let BRAKE_DISTANCE = 40.0
let CRAWL = 0.6
let STOP_WITHIN = 0.25
let GAP = 0.6

fn wrap(angle) {
    let turn = 2.0 * Math.pi
    return angle - turn * Math.floor(angle / turn)
}

export fn subway_loop_train(options) {
    let name = options.name
    let radius = options.radius
    let cars = 2
    if options["cars"] != null { cars = options.cars }
    let direction = 1.0
    if options["direction"] != null { direction = options.direction }
    let cruise = 9.0
    if options["speed"] != null { cruise = options.speed }
    let dwell = 12.0
    if options["dwell"] != null { dwell = options.dwell }
    let stop_angle = options.stop_angle
    let start_angle = stop_angle
    if options["start_angle"] != null { start_angle = options.start_angle }

    let pivot = T.position(0.0, options.rail_y, 0.0).rotation(0.0, start_angle, 0.0) { name = name + "_pivot" }
    for i in range(cars) {
        let car = subway_car({ name = name + "_car_" + i })
        // Spread the cars either side of the pivot's +X, along the circle.
        let offset = (i - (cars - 1) / 2.0) * (car.length + GAP) / radius
        let mount = T.rotation(0.0, offset, 0.0) { T.position(radius, 0.0, 0.0) { car.root } }
        pivot.attach(mount)
    }
    let motion = Velocity { name = name + "_motion" pivot }

    let state = { phase = "dwell" timer = dwell speed = 0.0 leaving = false }
    if start_angle != stop_angle { state.phase = "run" }
    fn yaw() {
        let q = pivot.trs().rotation_quat_xyzw
        return 2.0 * Math.atan2(q[1], q[3])
    }
    on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        // Distance along the track to the stop, ahead of the train.
        let ahead = wrap((stop_angle - yaw()) * direction) * radius
        if state.phase == "dwell" {
            state.speed = 0.0
            state.timer = state.timer - dt
            if state.timer <= 0.0 {
                state.phase = "run"
                state.leaving = true
            }
        } else {
            // Past halfway round, look for the stop again.
            if state.leaving && ahead < Math.pi * radius { state.leaving = false }
            let want = cruise
            if !state.leaving && ahead < BRAKE_DISTANCE {
                want = cruise * Math.sqrt(ahead / BRAKE_DISTANCE)
                if want < CRAWL { want = CRAWL }
                if ahead < STOP_WITHIN {
                    state.phase = "dwell"
                    state.timer = dwell
                    want = 0.0
                }
            }
            if want > state.speed {
                state.speed = state.speed + ACCELERATION * dt
                if state.speed > want { state.speed = want }
            } else { state.speed = want }
        }
        let rate = direction * state.speed / radius
        let delta = rate - motion.angular()[1]
        if Math.abs(delta) > 0.00001 { motion.rotate([0.0, delta, 0.0]) }
    })
    let root = T { name = name motion }
    return { root = root pivot = pivot motion = motion }
}

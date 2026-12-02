import { practice_target } from "../target_practice.mms"
import { avatar_model_uri } from "./rooftop_player.mms"

// A friendly NPC who walks to a fleet truck, takes the driver's seat (as a
// script driver) and drives it around a loop of ground points. It carries no
// weapon and fights nobody. Its avatar is tried first and, if its model
// doesn't load within PROBE_SECONDS (a missing optional model, or one that
// fails to import), the fallback is used instead.

let PROBE_SECONDS = 8.0
// The loop: a corner counts as reached within LOOP_REACH metres (turning
// starts early, as a truck needs room). Full steering at STEER_FULL_ANGLE
// radians off the line to the corner; slower while turning hard.
let LOOP_REACH = 7.0
let LOOP_THROTTLE = 0.6
let LOOP_TURN_THROTTLE = 0.35
let STEER_FULL_ANGLE = 0.6
// Steering is checked ten times a second, and the truck's input only changes
// when the rounded values do.
let DRIVE_STEP_SECONDS = 0.1

// Loads the model for choice out of sight under parent, then calls
// ready(true) once it imports, or ready(false) after PROBE_SECONDS. Built-in
// avatars (no model file) are ready at once.
export fn probe_avatar(choice, parent, ready) {
    let uri = avatar_model_uri(choice)
    if !uri {
        ready(true)
        return
    }
    let state = { done = false elapsed = 0.0 tick = null }
    let model = GLTF.new(uri) { name = "avatar_probe_" + choice }
    let staging = T.position(0.0, -10000.0, 0.0) { model }
    fn finish(ok) {
        if state.done { return }
        state.done = true
        state.tick.remove()
        staging.remove_subtree()
        ready(ok)
    }
    on(model, "GLTFInitialized", fn(event) { finish(true) })
    state.tick = on(world, "FrameTick", fn(event) {
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed >= PROBE_SECONDS { finish(false) }
    })
    parent.attach(staging)
}

// Drives truck (a pickup_truck with set_control_input) around points
// ([x, y, z] in order, looping) while it holds the truck's script driver.
// start(truck) heads for the nearest point; stop() brakes and lets go.
export fn truck_loop_driver(points) {
    let state = { truck = null index = 0 elapsed = 0.0 throttle = 0.0 steering = 0.0 tick = null }
    fn stop() {
        let truck = state.truck
        state.truck = null
        state.tick.bypass(true)
        if truck && truck.is_alive() { truck.set_control_input({ throttle = 0.0 steering = 0.0 brake = true }) }
    }
    fn steer() {
        let truck = state.truck
        if !truck.is_alive() || !truck.script_driver_active() {
            stop()
            return
        }
        let pose = truck.world_trs()
        let q = pose.rotation_quat_xyzw
        // The truck faces -Z.
        let fx = -2.0 * (q[0] * q[2] + q[3] * q[1])
        let fz = -(1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]))
        let goal = points[state.index]
        let dx = goal[0] - pose.translation[0]
        let dz = goal[2] - pose.translation[2]
        if dx * dx + dz * dz < LOOP_REACH * LOOP_REACH {
            state.index = (state.index + 1) % len(points)
            goal = points[state.index]
            dx = goal[0] - pose.translation[0]
            dz = goal[2] - pose.translation[2]
        }
        // Positive is to the right, as steering is.
        let angle = Math.atan2(fx * dz - fz * dx, fx * dx + fz * dz)
        let steering = Math.floor(Math.clamp(angle / STEER_FULL_ANGLE, -1.0, 1.0) * 10.0 + 0.5) / 10.0
        let throttle = LOOP_THROTTLE
        if Math.abs(angle) > 0.5 { throttle = LOOP_TURN_THROTTLE }
        if steering == state.steering && throttle == state.throttle { return }
        state.steering = steering
        state.throttle = throttle
        truck.set_control_input({ throttle = throttle steering = steering brake = false })
    }
    state.tick = on(world, "FrameTick", fn(event) {
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed < DRIVE_STEP_SECONDS { return }
        state.elapsed = 0.0
        steer()
    })
    state.tick.bypass(true)
    fn start(truck) {
        let here = truck.world_trs().translation
        let best = 0
        let best_d2 = -1.0
        for i in range(len(points)) {
            let dx = points[i][0] - here[0]
            let dz = points[i][2] - here[2]
            let d2 = dx * dx + dz * dz
            if best_d2 < 0.0 || d2 < best_d2 {
                best = i
                best_d2 = d2
            }
        }
        state.truck = truck
        state.index = best
        state.throttle = 0.0
        state.steering = 0.0
        state.elapsed = DRIVE_STEP_SECONDS
        state.tick.bypass(false)
    }
    return { start = start stop = stop remove = fn() { stop() state.tick.remove() } }
}

// options:
//   prefix        names (default "friendly_driver")
//   avatar        tried first (default "miku"); fallback if it won't load
//                 (default "mitten")
//   fleet, slot   a sakura_pickup_fleet and the slot index of the truck to drive
//   position, yaw where the NPC appears (on the ground near that truck)
//   ground_y      the ground's height under the truck (its door)
//   loop          [x, y, z] corners to drive around, in order
//   health_view   optional, as for practice_target
//   on_status(text) optional: "Loading miku…", "miku is driving" and so on
// Returns { root, spawn(), remove(), present() }.
export fn friendly_driver(options) {
    let prefix = "friendly_driver"
    if options["prefix"] != null { prefix = options.prefix }
    let avatar = "miku"
    if options["avatar"] != null { avatar = options.avatar }
    let fallback = "mitten"
    if options["fallback"] != null { fallback = options.fallback }
    let state = { target = null loading = false cancelled = false spawns = 0 }
    let root = T { name = prefix }
    let driver = truck_loop_driver(options.loop)
    fn status(text) { if options["on_status"] { options.on_status(text) } }
    // The pickup's driver's seat and door, as for the squad's driver.
    let ride = {
        truck = null chassis = null seat = [-0.33, 0.20, 0.30] door = [-1.95, 0.0, -0.25]
        ground_y = options.ground_y claim_driver = true on_seated = null
    }
    // Seated: drive the loop. Thrown out or getting out: brake.
    ride.on_seated = fn(seated) {
        if seated && ride.truck { driver.start(ride.truck) } else { driver.stop() }
    }
    options.fleet.bind_riders_at(options.slot, {
        spawn = fn(truck, chassis) {
            ride.truck = truck
            ride.chassis = chassis
        }
        retire = fn() {
            driver.stop()
            if state.target { state.target.leave_vehicle() }
            ride.truck = null
            ride.chassis = null
        }
    })
    fn build(choice) {
        state.spawns = state.spawns + 1
        let target = practice_target({
            prefix = prefix + "_" + state.spawns avatar = choice use_xr = true use_desktop = false
            position = options.position yaw = options.yaw strafe = 0.0 vehicle = ride
            health_view = options["health_view"]
        })
        root.attach(target.root)
        state.target = target
        status(choice + " is on the way to the truck")
    }
    fn spawn() {
        if state.target || state.loading { return }
        state.loading = true
        status("Loading " + avatar + "…")
        probe_avatar(avatar, root, fn(ok) {
            state.loading = false
            // Removed while loading.
            if state.cancelled {
                state.cancelled = false
                return
            }
            if ok { build(avatar) } else { build(fallback) }
        })
    }
    fn remove() {
        if state.loading {
            state.cancelled = true
            status("No driver")
        }
        if !state.target { return }
        driver.stop()
        state.target.remove()
        state.target = null
        status("No driver")
    }
    return { root = root spawn = spawn remove = remove
        present = fn() { return state.target != null || state.loading } }
}

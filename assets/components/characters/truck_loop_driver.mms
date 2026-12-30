// The loop: a corner counts as reached within LOOP_REACH metres (turning
// starts early, as a truck needs room). Full steering at STEER_FULL_ANGLE
// radians off the line to the corner; slower while turning hard.
let LOOP_REACH = 7.0
let LOOP_THROTTLE = 0.6
let LOOP_TURN_THROTTLE = 0.35
let STEER_FULL_ANGLE = 0.6
// Steering is checked, and the input sent, ten times a second.
let DRIVE_STEP_SECONDS = 0.1
let STALL_SECONDS = 2.0
let STALL_DISTANCE = 1.0
let REVERSE_SECONDS = 1.5
let REVERSE_THROTTLE = -0.5

// Drives truck (a pickup_truck with set_control_input) around points
// ([x, y, z] in order, looping) while it holds the truck's script driver.
// start(truck) switches the truck on and heads for the nearest point ahead;
// stop() brakes and lets go. The input is sent every step, not only when it
// changes, as anything that resets the truck's inputs (switching it on or
// off, a peer's update) would otherwise leave it parked. Stuck (under
// STALL_DISTANCE metres in STALL_SECONDS), it backs out for REVERSE_SECONDS.
export fn truck_loop_driver(points: any) -> any {
    let state = {
        truck = null index = 0 elapsed = 0.0 tick = null
        check_from = null stall = 0.0 reverse = 0.0 reverse_steering = 0.0
    }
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
        let here = pose.translation
        if state.reverse > 0.0 {
            state.reverse = state.reverse - DRIVE_STEP_SECONDS
            truck.set_control_input({ throttle = REVERSE_THROTTLE steering = state.reverse_steering brake = false })
            if state.reverse <= 0.0 {
                state.check_from = here
                state.stall = 0.0
            }
            return
        }
        let q = pose.rotation_quat_xyzw
        // The truck faces -Z.
        let fx = -2.0 * (q[0] * q[2] + q[3] * q[1])
        let fz = -(1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]))
        let goal = points[state.index]
        let dx = goal[0] - here[0]
        let dz = goal[2] - here[2]
        if dx * dx + dz * dz < LOOP_REACH * LOOP_REACH {
            state.index = (state.index + 1) % len(points)
            goal = points[state.index]
            dx = goal[0] - here[0]
            dz = goal[2] - here[2]
        }
        // Positive is to the right, as steering is.
        let angle = Math.atan2(fx * dz - fz * dx, fx * dx + fz * dz)
        let steering = Math.clamp(angle / STEER_FULL_ANGLE, -1.0, 1.0)
        let throttle = LOOP_THROTTLE
        if Math.abs(angle) > 0.5 { throttle = LOOP_TURN_THROTTLE }
        truck.set_control_input({ throttle = throttle steering = steering brake = false })
        // Stuck against something: back out, wheels the other way.
        state.stall = state.stall + DRIVE_STEP_SECONDS
        if state.stall >= STALL_SECONDS {
            let mx = here[0] - state.check_from[0]
            let mz = here[2] - state.check_from[2]
            if mx * mx + mz * mz < STALL_DISTANCE * STALL_DISTANCE {
                state.reverse = REVERSE_SECONDS
                state.reverse_steering = -steering
            }
            state.check_from = here
            state.stall = 0.0
        }
    }
    state.tick = on(world, "FrameTick", fn(event) {
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed < DRIVE_STEP_SECONDS { return }
        state.elapsed = 0.0
        steer()
    })
    state.tick.bypass(true)
    fn start(truck: any) {
        let pose = truck.world_trs()
        let here = pose.translation
        let q = pose.rotation_quat_xyzw
        let fx = -2.0 * (q[0] * q[2] + q[3] * q[1])
        let fz = -(1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]))
        // The nearest corner ahead whose next leg carries on the way the truck
        // faces (a road driven both ways has a corner for each), else the
        // nearest ahead, else the nearest of all.
        let best = 0
        let best_rank = 3
        let best_d2 = 0.0
        for i in range(len(points)) {
            let next = points[(i + 1) % len(points)]
            let dx = points[i][0] - here[0]
            let dz = points[i][2] - here[2]
            let d2 = dx * dx + dz * dz
            let rank = 2
            if fx * dx + fz * dz > 0.0 {
                rank = 1
                if fx * (next[0] - points[i][0]) + fz * (next[2] - points[i][2]) > 0.0 { rank = 0 }
            }
            if rank < best_rank || (rank == best_rank && d2 < best_d2) {
                best = i
                best_rank = rank
                best_d2 = d2
            }
        }
        state.truck = truck
        state.index = best
        state.check_from = here
        state.stall = 0.0
        state.reverse = 0.0
        // Lights and dash on, as for a player driver.
        truck.set_powered(true)
        state.elapsed = DRIVE_STEP_SECONDS
        state.tick.bypass(false)
    }
    return { start = start stop = stop remove = fn() { stop() state.tick.remove() } }
}

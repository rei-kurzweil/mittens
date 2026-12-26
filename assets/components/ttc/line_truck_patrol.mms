import { f32, vec3 } from "types"
import { station_place } from "./station_place.mms"

// The Mittens' truck patrol on Line 1: off College's west platform onto the
// track beside it (the train keeps to the other one), then up and down that
// track between PATROL_FROM and PATROL_TO looking for players. The pickup
// faces Union with its machine gun over the tailgate, and can't turn round
// between the walls: it drives forward toward Union and backs up the other
// way. With a player within NOTICE along the line it goes to stand
// GUN_DISTANCE on their Union side, which puts them in front of the gun.
//
// It's a subway_raider_transport road: { points, ground_at, patrol }. Also
// tick(dt): a truck its crew left somewhere is replaced at College once no
// player has been by it for LEFT_SECONDS.
//
// options: line (ttc_line_1's result), truck (college_truck's), players()
// ([{ point, alive() }]).
type LineTruckPatrolOptions = { line: any, truck: any, players: any }

let HOME = "college"
let PATROL_FROM = "king"
let PATROL_TO = "bloor_yonge"
// The track's middle and the trackbed, in the station's frame
// (SUBWAY_SECTION's track_x and slab_top).
let LANE_X = -1.9
let TRACKBED = -1.3
// Off the platform: it stands at x -6.5 facing -Z, and is over the track
// well before the platform's end.
let EXIT = [[-6.5, -3.0], [-5.0, -7.5], [-2.6, -12.5], [-1.9, -18.0]]
let NOTICE = 250.0
let GUN_DISTANCE = 9.0
let ARRIVED = 2.5
let PAUSE_SECONDS = 3.0
let LOOK_AHEAD = 7.0
// Not getting anywhere for STALL_SECONDS: it goes the other way a while;
// after MOST_STALLS in a row the crew get out.
let STALL_SECONDS = 5.0
let MOST_STALLS = 4
let LEFT_SECONDS = 20.0
let LEFT_DISTANCE = 60.0

export fn line_truck_patrol(options: LineTruckPatrolOptions) -> any {
    let line = options.line
    let stops = {}
    for stop in line.stops { stops[stop.id] = stop }
    let place = station_place(stops[HOME])
    // The line is straight here, so the home station's Z runs along it all.
    let low = place.local(station_place(stops[PATROL_FROM]).point(0.0, 0.0, 0.0))[2]
    let high = place.local(station_place(stops[PATROL_TO]).point(0.0, 0.0, 0.0))[2]
    let state = { leg = 0 sweep = -1.0 pause = 0.0 last = null stalled = 0.0 stalls = 0 back_off = 0.0 left = false alone = 0.0 }

    fn ground_at(point: vec3) -> f32 {
        let p = place.local(point)
        let y = 0.0
        if p[1] < -0.65 { y = TRACKBED }
        return point[1] - p[1] + y
    }
    // The nearest living player on the line, as their Z along it, or null.
    fn quarry(z: f32) -> any {
        let best = NOTICE
        let found = null
        for player in options.players() {
            if player["alive"] && !player.alive() { continue }
            let p = place.local(player.point)
            if p[1] < -2.5 || p[1] > 6.0 || Math.abs(p[0]) > 12.0 || p[2] < low || p[2] > high { continue }
            let distance = Math.abs(p[2] - z)
            if distance < best {
                best = distance
                found = p[2]
            }
        }
        return found
    }
    // Toward [x, z], front first (way 1) or tail first (way -1).
    fn steer(pose: any, here: vec3, to: any, way: f32) -> any {
        let q = pose.rotation_quat_xyzw
        let fx = -2.0 * (q[0] * q[2] + q[3] * q[1]) * way
        let fz = -(1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1])) * way
        let goal = place.point(to[0], 0.0, to[1])
        let dx = goal[0] - here[0]
        let dz = goal[2] - here[2]
        let angle = Math.atan2(fx * dz - fz * dx, fx * dx + fz * dz)
        let throttle = 0.8
        if Math.abs(angle) > 0.35 { throttle = 0.4 }
        // Backing up, the wheels turn the other way for the same turn.
        return { throttle = throttle * way steering = Math.clamp(angle / 0.5, -1.0, 1.0) * way brake = false }
    }
    fn begin() {
        state.leg = 0
        state.sweep = -1.0
        state.pause = 0.0
        state.last = null
        state.stalled = 0.0
        state.stalls = 0
        state.back_off = 0.0
        state.left = false
    }
    let hold = { throttle = 0.0 steering = 0.0 brake = true }
    // 0 while it gets along, 1 when it's stuck, 2 when it has been too often.
    fn note_progress(here: vec3, dt: f32) -> f32 {
        let moved = 10.0
        if state.last {
            let dx = here[0] - state.last[0]
            let dz = here[2] - state.last[2]
            moved = Math.sqrt(dx * dx + dz * dz)
        }
        if moved > 1.0 {
            if state.last && state.back_off <= 0.0 { state.stalls = 0 }
            state.last = here
            state.stalled = 0.0
            return 0
        }
        state.stalled = state.stalled + dt
        if state.stalled < STALL_SECONDS { return 0 }
        state.stalled = 0.0
        state.stalls = state.stalls + 1
        if state.stalls >= MOST_STALLS { return 2 }
        return 1
    }
    fn drive(pose: any, dt: f32) -> any {
        let here = pose.translation
        let p = place.local(here)
        if state.leg < len(EXIT) {
            let stuck = note_progress(here, dt)
            if stuck == 2 { return null }
            let to = EXIT[state.leg]
            let dx = to[0] - p[0]
            let dz = to[1] - p[2]
            // Passed or reached: they lie one after another down -Z.
            if dx * dx + dz * dz < 2.5 || p[2] < to[1] { state.leg = state.leg + 1 }
            return steer(pose, here, to, 1.0)
        }
        // Still up on a platform: no way down from here.
        if p[1] > -0.4 && state.stalls > 1 { return null }
        let target = quarry(p[2])
        let goal = low
        if target != null {
            // Tailgate toward them (+Z).
            goal = Math.clamp(target - GUN_DISTANCE, low, high)
        } else {
            if state.sweep > 0.0 { goal = high }
            if state.pause > 0.0 {
                state.pause = state.pause - dt
                return hold
            }
        }
        let off = goal - p[2]
        if state.back_off > 0.0 { state.back_off = state.back_off - dt }
        else if Math.abs(off) < ARRIVED {
            state.last = null
            if target == null {
                state.sweep = -state.sweep
                state.pause = PAUSE_SECONDS
            }
            return hold
        }
        let stuck = note_progress(here, dt)
        if stuck == 2 { return null }
        if stuck == 1 { state.back_off = 2.0 }
        let way = 1.0
        if off > 0.0 { way = -1.0 }
        if state.back_off > 0.0 { way = -way }
        return steer(pose, here, [LANE_X, p[2] - way * LOOK_AHEAD], way)
    }
    fn far_from(a: vec3, b: vec3, distance: f32) -> bool {
        let dx = a[0] - b[0]
        let dy = a[1] - b[1]
        let dz = a[2] - b[2]
        return dx * dx + dy * dy + dz * dz > distance * distance
    }
    fn tick(dt: f32) {
        if !state.left { return }
        let pickup = options.truck.fleet.truck_at(0)
        // Wrecked: it comes back by itself.
        if !pickup { state.left = false return }
        let at = pickup.truck.world_trs().translation
        if pickup.truck.drive_status().mounted || !far_from(at, options.truck.home, 8.0) { state.left = false return }
        for player in options.players() {
            if !far_from(player.point, at, LEFT_DISTANCE) { state.alone = 0.0 return }
        }
        state.alone = state.alone + dt
        if state.alone < LEFT_SECONDS { return }
        state.left = false
        options.truck.replace()
    }
    return { points = [options.truck.home] ground_at = ground_at tick = tick
        patrol = { begin = begin drive = drive ended = fn() { state.left = true state.alone = 0.0 } } }
}

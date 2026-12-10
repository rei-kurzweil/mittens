import { subway_line_point, subway_line_station } from "./subway_loop_layout.mms"

let CROSSING_X = 120.0
let BOARD_TIMEOUT = 90.0
let STALL_TIMEOUT = 12.0
let JUMP_SECONDS = 0.65
let CROSSING_TURN_POINTS = 5

fn distance_squared(a, b) {
    let x = a[0] - b[0]
    let y = a[1] - b[1]
    let z = a[2] - b[2]
    return x * x + y * y + z * z
}

// On the ground plane (route points are at y 0).
fn flat_squared(a, b) {
    let x = a[0] - b[0]
    let z = a[2] - b[2]
    return x * x + z * z
}

fn road_to_platform(layout) {
    let line = layout.line
    let crossing_z = line.portal_run + line.turn_radius
    let turn_radius = 4.2
    let points = [[CROSSING_X + 8.0, 0.0, 58.0], [CROSSING_X, 0.0, 49.0]]
    // The truck turns west gradually, keeping its front wheels on the apron.
    for i in range(CROSSING_TURN_POINTS) {
        let angle = (Math.pi / 2.0) * i / (CROSSING_TURN_POINTS - 1)
        points.push([CROSSING_X - turn_radius * (1.0 - Math.cos(angle)), 0.0,
            crossing_z + turn_radius * (1.0 - Math.sin(angle))])
    }
    let station = subway_line_station(layout)
    let portal_x = layout.straight_half + layout.curve_radius
    let from = station + layout.straight_half + layout.curve_radius * Math.pi / 2.0 +
        line.portal_run + line.turn_radius * Math.pi / 2.0 + CROSSING_X - portal_x - line.turn_radius - turn_radius
    let stop = station + 12.0
    let count = Math.ceil((from - stop) / 4.0)
    for i in range(count) {
        let p = subway_line_point(layout, from + (stop - from) * (i + 1) / count)
        points.push([p[0], 0.0, p[1]])
    }
    return points
}

// The practice NPC owns feet, seats and driver claims. This controls one trip
// at a time, including the transition from the truck to the walking patrol.
// remote_head: fn() returning the other player's head position, or null.
export fn subway_raider_transport(layout, fleet, truck_index, root, slots, remote_head, road) {
    let route = []
    if road { route = road.points } else { route = road_to_platform(layout) }
    let state = { trip = null elapsed = 0.0 }

    fn assign(slot, vehicle, driving) {
        slot.ride.truck = null
        if driving { slot.ride.truck = vehicle.truck }
        slot.ride.chassis = vehicle.chassis
        slot.ride.claim_driver = driving
        slot.ride.board_enabled = true
        if road { slot.ride.ground_y = route[nearest_waypoint(vehicle.truck.world_trs().translation).index][1] }
        slot.ride.seat = [0.33, 0.20, 0.30]
        slot.ride.door = [1.95, 0.0, -0.25]
        if driving {
            slot.ride.seat = [-0.33, 0.20, 0.30]
            slot.ride.door = [-1.95, 0.0, -0.25]
        }
    }
    // A player aboard (driving, in the passenger seat or in the bed): no trip
    // starts, and one under way stops, so a raider never drives a player off.
    // The local player rides attached under the truck; the other player's
    // avatar isn't, so on the host a head over the truck counts (within
    // 3.5 m across, from 1 m below its origin to 4 m above).
    fn player_aboard(truck) {
        if truck.query("#local_root") != null { return true }
        if !remote_head { return false }
        let head = remote_head()
        if !head { return false }
        let at = truck.world_trs().translation
        let dy = head[1] - at[1]
        return flat_squared(head, at) < 3.5 * 3.5 && dy > -1.0 && dy < 4.0
    }
    // The route point nearest a position (on the ground plane), and how far.
    fn nearest_waypoint(at) {
        let best = 0
        let best_distance = null
        for i in range(len(route)) {
            let distance = flat_squared(at, route[i])
            if best_distance == null || distance < best_distance {
                best = i
                best_distance = distance
            }
        }
        // Between it and the next one: carry on, don't turn back.
        if best < len(route) - 1 && flat_squared(at, route[best + 1]) < flat_squared(route[best], route[best + 1]) {
            best = best + 1
        }
        return { index = best distance = Math.sqrt(flat_squared(at, route[best])) }
    }
    // Beside the truck's driver door: on the terrace there, else (in the
    // tunnel) a little above the truck's origin, to drop to the ground.
    fn driver_approach(pickup, offset) {
        let pose = pickup.truck.world_trs()
        let at = pose.translation
        let q = pose.rotation_quat_xyzw
        let side_x = 1.0 - 2.0 * (q[1] * q[1] + q[2] * q[2])
        let side_z = 2.0 * (q[0] * q[2] - q[3] * q[1])
        let y = at[1] + 0.5
        if Math.abs(at[1] - layout.terrace.y) < 3.0 { y = layout.terrace.y }
        if road { y = route[nearest_waypoint(at).index][1] }
        return [at[0] - offset * side_x, y, at[2] - offset * side_z]
    }
    fn squad_pickup() {
        if !fleet || truck_index == null { return null }
        let pickup = fleet.truck_at(truck_index)
        if !pickup || !pickup.chassis { return null }
        return pickup
    }
    fn parked_at_platform(near) { return near.index == len(route) - 1 && near.distance < 6.0 }
    fn occupied(truck) {
        return truck.script_driver_active() || truck.drive_status().mounted || player_aboard(truck)
    }
    fn begin_drive(slot, pickup, near) {
        let start = driver_approach(pickup, 2.35)
        state.trip = { pickup = pickup driver = slot passenger = null phase = "board" elapsed = 0.0
            waypoint = near.index best = null stalled = 0.0 jumps = [] start = start previous = null }
        assign(slot, pickup, true)
        print("[raider_transport] raider approaching the driver door for route point " + near.index + " of " + len(route))
        return start
    }

    // On deployment the driver starts a short walk from the door and waits
    // there if a player has the truck.
    fn stage_driver() {
        if state.trip || !fleet || truck_index == null { return null }
        let pickup = squad_pickup()
        if !pickup { return [route[0][0], layout.terrace.y, route[0][2]] }
        if parked_at_platform(nearest_waypoint(pickup.truck.world_trs().translation)) { return null }
        return driver_approach(pickup, 5.5)
    }
    fn dispatch_driver(slot) {
        if state.trip { return }
        let pickup = squad_pickup()
        if !pickup { return }
        let near = nearest_waypoint(pickup.truck.world_trs().translation)
        if parked_at_platform(near) {
            slot.truck_deployment = false
        } else if !occupied(pickup.truck) {
            begin_drive(slot, pickup, near)
        }
    }

    // Where a respawning raider comes back: by the Mittens' truck, wherever
    // it has got to (each run moves the raiders' base forward).
    // - Parked at the end of the route (by the lower platform): on the
    //   platform beside it.
    // - No trip under way and nobody else driving it: beside its door, as
    //   its driver, to take it on from the route point nearest it.
    // - A trip still boarding without a passenger: as the passenger.
    // - Otherwise (on its way, wrecked or being replaced): null, and the
    //   raider rides the train as before.
    fn respawn_at(slot) {
        if !fleet || truck_index == null { return null }
        let pickup = squad_pickup()
        if !pickup {
            print("[raider_transport] no truck to respawn by (wrecked or being replaced): the raider takes the train")
            return null
        }
        let at = pickup.truck.world_trs().translation
        let near = nearest_waypoint(at)
        if parked_at_platform(near) {
            if road { return road.disembark(at, 0.0) }
            let platform = layout.platform
            let x = Math.clamp(at[0], platform.min_x + 1.0, platform.max_x - 1.0)
            return [x, platform.top, platform.edge_z - 1.2]
        }
        let trip = state.trip
        if trip {
            if trip.phase != "board" || trip.passenger != null || trip.pickup.truck != pickup.truck { return null }
            trip.passenger = slot
            assign(slot, trip.pickup, false)
            return trip.start
        }
        if occupied(pickup.truck) {
            print("[raider_transport] the truck is taken (someone driving or a player aboard): the raider takes the train")
            return null
        }
        return begin_drive(slot, pickup, near)
    }

    // A new driver brings the nearest raider out (within 100 m) as its passenger.
    fn recruit(driver) {
        let trip = state.trip
        if !trip || trip.driver != driver || trip.passenger != null { return }
        let best = 100.0 * 100.0
        let passenger = null
        for slot in slots {
            if slot == trip.driver || slot.truck_deployment || !slot.current || !slot.current.alive() || slot.replace { continue }
            let distance = distance_squared(slot.current.center(), trip.start)
            if distance <= best { best = distance passenger = slot }
        }
        if !passenger { return }
        if passenger.aboard {
            let pose = passenger.current.root.world_trs()
            root.attach(passenger.current.root)
            passenger.current.root.world_trs(pose)
            passenger.aboard = false
        }
        trip.passenger = passenger
        assign(passenger, trip.pickup, false)
    }

    fn leave(slot) {
        if !slot { return }
        if slot.current { slot.current.leave_vehicle() }
        slot.ride.board_enabled = false
        slot.ride.chassis = null
        slot.ride.truck = null
    }
    fn brake(truck) {
        if truck.is_alive() && truck.script_driver_active() {
            truck.set_control_input({ throttle = 0.0 steering = 0.0 brake = true })
        }
    }
    // Every trip's end is logged with why, the phase and the route point it
    // had reached (of how many), so a trip that never reaches the station
    // says where and why it stopped.
    fn end(reason) {
        let trip = state.trip
        print("[raider_transport] trip ended (" + reason + ") in " + trip.phase + " at route point " + trip.waypoint + " of " + len(route))
        brake(trip.pickup.truck)
        leave(trip.passenger)
        leave(trip.driver)
        state.trip = null
    }
    fn alive(slot) { return slot && slot.current && slot.current.alive() }

    fn leap(trip, slot, offset, position) {
        if !alive(slot) || !slot.current.seated() { leave(slot) return }
        let platform = layout.platform
        let x = Math.clamp(position[0] + offset, platform.min_x + 1.0, platform.max_x - 1.0)
        let start = [x, position[1] + 0.60, position[2] - 0.60]
        let landing = [x, platform.top, platform.edge_z - 1.2]
        if road {
            start = [position[0] + offset, position[1] + 0.60, position[2] + 0.60]
            landing = road.disembark(position, offset)
        }
        let npc = slot.current.npc
        slot.ride.board_enabled = false
        slot.current.leave_vehicle()
        if npc.velocity {
            npc.locomotion.set_enabled(false)
            npc.velocity.reset()
        }
        trip.jumps.push({ slot = slot target = slot.current start = start landing = landing })
    }
    fn advance_jumps(trip, dt) {
        trip.elapsed = trip.elapsed + dt
        let u = Math.min(trip.elapsed / JUMP_SECONDS, 1.0)
        for jump in trip.jumps {
            if jump.slot.current != jump.target { continue }
            let npc = jump.target.npc
            if jump.target.alive() {
                let a = jump.start
                let b = jump.landing
                npc.root.set_translation([
                    a[0] + (b[0] - a[0]) * u,
                    a[1] + (b[1] - a[1]) * u + 0.9 * 4.0 * u * (1.0 - u),
                    a[2] + (b[2] - a[2]) * u,
                ], "world")
            }
            if npc.velocity && (u == 1.0 || !jump.target.alive()) { npc.locomotion.set_enabled(true) }
        }
        if u == 1.0 {
            trip.driver.truck_deployment = false
            end("arrived")
        }
    }

    fn tick(dt) {
        state.elapsed = state.elapsed + dt
        let trip = state.trip
        if !trip { return }
        if trip.phase == "jump" { advance_jumps(trip, dt) return }
        let truck = trip.pickup.truck
        if !alive(trip.driver) { end("driver died") return }
        if !truck.is_alive() { end("truck wrecked") return }
        if player_aboard(truck) { end("player aboard") return }
        if trip.passenger && !alive(trip.passenger) { leave(trip.passenger) trip.passenger = null }
        if trip.phase == "board" {
            trip.elapsed = trip.elapsed + dt
            if trip.driver.current.seated() {
                if !truck.script_driver_active() { end("driver seated without the driver claim") return }
                if !trip.passenger || trip.passenger.current.seated() || trip.elapsed >= BOARD_TIMEOUT {
                    if trip.passenger && !trip.passenger.current.seated() {
                        leave(trip.passenger)
                        trip.passenger = null
                    }
                    truck.set_powered(true)
                    trip.phase = "drive"
                    let with = "alone"
                    if trip.passenger { with = "with a passenger" }
                    print("[raider_transport] driving " + with + " from route point " + trip.waypoint + " of " + len(route))
                }
            } else if trip.elapsed >= BOARD_TIMEOUT { end("driver never got in") }
            return
        }
        if !truck.script_driver_active() { end("driver claim lost") return }
        if !trip.driver.current.seated() { end("driver left the seat") return }
        let pose = truck.world_trs()
        let here = pose.translation
        let speed = 0.0
        if road {
            if trip.previous && dt > 0.0 { speed = Math.sqrt(flat_squared(here, trip.previous)) / dt }
            trip.previous = here
        }
        let goal = route[trip.waypoint]
        let dx = goal[0] - here[0]
        let dz = goal[2] - here[2]
        let distance = Math.sqrt(dx * dx + dz * dz)
        let final = trip.waypoint == len(route) - 1
        let reach = 3.2
        if trip.waypoint >= 2 && trip.waypoint < 2 + CROSSING_TURN_POINTS { reach = 1.1 }
        if road { reach = 1.35 }
        if final { reach = 2.0 }
        if distance < reach {
            if final {
                brake(truck)
                leap(trip, trip.passenger, -0.65, here)
                leap(trip, trip.driver, 0.65, here)
                trip.phase = "jump"
                trip.elapsed = 0.0
            } else {
                trip.waypoint = trip.waypoint + 1
                if trip.waypoint % 5 == 0 { print("[raider_transport] reached route point " + trip.waypoint + " of " + len(route)) }
                trip.best = null
                trip.stalled = 0.0
            }
            return
        }
        if trip.best == null || distance < trip.best - 0.4 {
            trip.best = distance
            trip.stalled = 0.0
        } else {
            trip.stalled = trip.stalled + dt
            if trip.stalled >= STALL_TIMEOUT {
                print("[raider_transport] stuck at " + Math.round(here[0]) + ", " + Math.round(here[1]) + ", " + Math.round(here[2]) + ", " + Math.round(distance) + " m from the next route point")
                end("stalled " + STALL_TIMEOUT + " s")
                return
            }
        }
        let q = pose.rotation_quat_xyzw
        let fx = -2.0 * (q[0] * q[2] + q[3] * q[1])
        let fz = -(1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]))
        let angle = Math.atan2(fx * dz - fz * dx, fx * dx + fz * dz)
        let throttle = 0.65
        if Math.abs(angle) > 0.35 || final { throttle = 0.32 }
        let braking = false
        if road {
            // Limit speed on the lofted road so momentum does not carry the
            // pickup outside the curve before its chassis has turned.
            throttle = 0.65
            let limit = 3.0
            if Math.abs(angle) > 0.26 || final { limit = 1.9 }
            braking = speed > limit
        }
        truck.set_control_input({ throttle = throttle steering = Math.clamp(angle / 0.5, -1.0, 1.0) brake = braking })
    }
    fn removing(slot) {
        let trip = state.trip
        if !trip { return }
        if trip.driver == slot && trip.phase != "jump" { end("driver removed") }
        else if trip.passenger == slot { leave(slot) trip.passenger = null }
    }
    return { stage_driver = stage_driver dispatch_driver = dispatch_driver respawn_at = respawn_at recruit = recruit tick = tick removing = removing }
}

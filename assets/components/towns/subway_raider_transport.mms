import { subway_line_point, subway_line_station } from "./subway_loop_layout.mms"

let CROSSING_X = 120.0
let BOARD_TIMEOUT = 90.0
// A seated driver waits this long for its gunner and passenger, then goes
// without whoever isn't in; a rider seated this long with no driver in
// moves over and drives.
let RIDER_WAIT = 5.0
let DRIVER_WAIT = 5.0
// The gunner works the bed's machine-gun turret (cargo.turret_npc): on the
// bed floor in front of it (chassis space; the turret stands at (0, 0.60,
// 2.02) facing the tailgate), boarding from beside the bed. It fires in
// strings at its target (within the turret's swing), TURRET_POINTS for each
// shot that would land: 1.5 times a raider's own full-auto pistol shot
// (target_combat's AUTO_POINTS, 0.5), as the turret's hits are a pistol's.
let GUNNER_SEAT = [0.0, 0.65, 1.62]
let GUNNER_DOOR = [1.95, 0.0, 1.60]
let TURRET_BURST = 1.2
let TURRET_PAUSE = 1.6
let TURRET_POINTS = 0.75
let TURRET_HALF_WIDTH = 0.6
let TURRET_COVER_MARGIN = 1.0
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

// The direction a pose fires along (its -Z).
fn forward(q) {
    return [-2.0 * (q[0] * q[2] + q[3] * q[1]), -2.0 * (q[1] * q[2] - q[3] * q[0]),
        -(1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]))]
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
// A trip's riders: its driver, a gunner on the bed's turret (when the truck
// has one; filled before the passenger seat) and a passenger.
// remote_head: fn() returning the other player's head position, or null.
// road.patrol (optional: { begin(), drive(pose, dt), ended() }) drives the
// truck in place of a run along road.points to a platform: drive returns the
// control input each frame, or null to stop and get out. The truck's crew then
// come by themselves (join), nobody respawns by it, and road.points[0] is
// where it waits; road.ground_at(point) is the ground's height by it.
export fn subway_raider_transport(layout, fleet, truck_index, root, slots, remote_head, road) {
    let route = []
    if road { route = road.points } else { route = road_to_platform(layout) }
    let state = { trip = null elapsed = 0.0 }
    let patrol = null
    if road && road["patrol"] { patrol = road.patrol }

    // role: "driver", "gunner" or "passenger".
    fn assign(slot, vehicle, role) {
        let driving = role == "driver"
        slot.ride.truck = null
        if driving { slot.ride.truck = vehicle.truck }
        slot.ride.chassis = vehicle.chassis
        slot.ride.claim_driver = driving
        slot.ride.board_enabled = true
        if road { slot.ride.ground_y = road_height(vehicle.truck.world_trs().translation) }
        slot.ride.seat = [0.33, 0.20, 0.30]
        slot.ride.door = [1.95, 0.0, -0.25]
        if driving {
            slot.ride.seat = [-0.33, 0.20, 0.30]
            slot.ride.door = [-1.95, 0.0, -0.25]
        }
        // The gunner stands at the gun (the ride table is reused, so every
        // role sets this).
        slot.ride.stand = role == "gunner"
        if role == "gunner" {
            slot.ride.seat = GUNNER_SEAT
            slot.ride.door = GUNNER_DOOR
        }
    }
    fn turret_of(pickup) {
        if pickup && pickup["cargo"] && pickup.cargo["turret_npc"] { return pickup.cargo.turret_npc }
        return null
    }
    // A player aboard (driving, in the passenger seat or in the bed): no trip
    // starts, and one under way stops, so a raider never drives a player off.
    // This machine's player: the truck's riders_aboard (pickup_truck); the
    // other player's avatar isn't mounted here, so on the host a head over
    // the truck counts (within 3.5 m across, from 1 m below its origin to
    // 4 m above).
    fn player_aboard(truck) {
        if truck["riders_aboard"] && truck.riders_aboard() { return true }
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
    fn road_height(at) {
        if road["ground_at"] { return road.ground_at(at) }
        return route[nearest_waypoint(at).index][1]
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
        if road { y = road_height(at) }
        return [at[0] - offset * side_x, y, at[2] - offset * side_z]
    }
    fn squad_pickup() {
        if !fleet || truck_index == null { return null }
        let pickup = fleet.truck_at(truck_index)
        if !pickup || !pickup.chassis { return null }
        return pickup
    }
    fn parked_at_platform(near) { return !patrol && near.index == len(route) - 1 && near.distance < 6.0 }
    fn occupied(truck) {
        return truck.script_driver_active() || truck.drive_status().mounted || player_aboard(truck)
    }
    fn begin_drive(slot, pickup, near) {
        let start = driver_approach(pickup, 2.35)
        state.trip = { pickup = pickup driver = slot passenger = null gunner = null phase = "board" elapsed = 0.0
            waited = 0.0 idle = 0.0 burst = 0.0 waypoint = near.index best = null stalled = 0.0 jumps = [] start = start
            previous = null }
        assign(slot, pickup, "driver")
        if patrol { patrol.begin() }
        print("[raider_transport] raider approaching the driver door for route point " + near.index + " of " + len(route))
        return start
    }

    // On deployment the driver starts a short walk from the door. With no
    // truck (wrecked or being replaced) it spawns as the others do and
    // walks to the station.
    fn stage_driver() {
        if patrol || state.trip || !fleet || truck_index == null { return null }
        let pickup = squad_pickup()
        if !pickup { return null }
        if parked_at_platform(nearest_waypoint(pickup.truck.world_trs().translation)) { return null }
        return driver_approach(pickup, 5.5)
    }
    // A truck that's gone, parked at the platform or taken (a player
    // aboard, someone driving) sends the driver walking to the station
    // instead: waiting by it, it stood there for good.
    fn dispatch_driver(slot) {
        if state.trip { return }
        let pickup = squad_pickup()
        if !pickup {
            slot.truck_deployment = false
            return
        }
        let near = nearest_waypoint(pickup.truck.world_trs().translation)
        if parked_at_platform(near) || occupied(pickup.truck) {
            if occupied(pickup.truck) { print("[raider_transport] the truck is taken: the driver walks to the station") }
            slot.truck_deployment = false
        } else {
            begin_drive(slot, pickup, near)
            recruit(slot)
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
        if patrol || !fleet || truck_index == null { return null }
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
            let role = open_role(trip)
            if trip.phase != "board" || role == null || trip.pickup.truck != pickup.truck { return null }
            take_role(trip, slot, role)
            return trip.start
        }
        if occupied(pickup.truck) {
            print("[raider_transport] the truck is taken (someone driving or a player aboard): the raider takes the train")
            return null
        }
        return begin_drive(slot, pickup, near)
    }

    // The seat a trip still has open: the turret first, then the passenger's.
    fn open_role(trip) {
        if !trip.gunner && turret_of(trip.pickup) { return "gunner" }
        if !trip.passenger { return "passenger" }
        return null
    }
    fn take_role(trip, slot, role) {
        if role == "gunner" { trip.gunner = slot } else { trip.passenger = slot }
        assign(slot, trip.pickup, role)
    }
    fn riding(trip, slot) { return slot == trip.driver || slot == trip.passenger || slot == trip.gunner }

    // A new driver brings the nearest raiders out (within 100 m): one to the
    // turret, one to the passenger seat.
    fn recruit(driver) {
        let trip = state.trip
        if !trip || trip.driver != driver { return }
        for pick in range(2) {
            let role = open_role(trip)
            if role == null { return }
            let best = 100.0 * 100.0
            let rider = null
            for slot in slots {
                if riding(trip, slot) || slot.truck_deployment || !slot.current || !slot.current.alive() || slot.replace { continue }
                let distance = distance_squared(slot.current.center(), trip.start)
                if distance <= best { best = distance rider = slot }
            }
            if !rider { return }
            if rider.aboard {
                let pose = rider.current.root.world_trs()
                root.attach(rider.current.root)
                rider.current.root.world_trs(pose)
                rider.aboard = false
            }
            take_role(trip, rider, role)
        }
    }

    fn leave(slot) {
        if !slot { return }
        if slot.current { slot.current.leave_vehicle() }
        slot.ride.board_enabled = false
        slot.ride.chassis = null
        slot.ride.truck = null
    }
    // The gunner lets go of the turret (while the truck still stands).
    fn release_turret(trip) {
        let turret = turret_of(trip.pickup)
        if turret && trip.pickup.truck.is_alive() { turret.take(false) }
    }
    fn drop_gunner(trip) {
        release_turret(trip)
        leave(trip.gunner)
        trip.gunner = null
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
        release_turret(trip)
        leave(trip.passenger)
        leave(trip.gunner)
        leave(trip.driver)
        state.trip = null
        if patrol { patrol.ended() }
    }
    // No driver in for DRIVER_WAIT: a seated rider climbs out and goes round
    // to the driver's door; the driver who never got in takes its place.
    fn take_over(trip, rider) {
        let role = "passenger"
        if rider == trip.gunner { role = "gunner" release_turret(trip) }
        print("[raider_transport] no driver in for " + DRIVER_WAIT + " s: the " + role + " moves over to drive")
        let old = trip.driver
        rider.current.leave_vehicle()
        if role == "gunner" { trip.gunner = null } else { trip.passenger = null }
        trip.driver = rider
        rider.truck_deployment = old.truck_deployment
        old.truck_deployment = false
        assign(rider, trip.pickup, "driver")
        if alive(old) { take_role(trip, old, role) } else { leave(old) }
        trip.elapsed = 0.0
        trip.idle = 0.0
    }
    // A seated gunner keeps the turret on its target, firing in strings.
    fn work_turret(trip, dt) {
        let turret = turret_of(trip.pickup)
        if !turret { return }
        let gunner = trip.gunner
        let manning = alive(gunner) && gunner.current.seated()
        if manning && !turret.taken() { turret.on_shot(gunner_shot) }
        turret.take(manning)
        // Standing behind the handles, a hand on each (null lets go).
        if gunner && gunner.current {
            if manning { gunner.current.man_turret(turret) } else { gunner.current.man_turret(null) }
        }
        if !manning { return }
        let target = gunner.target
        let live = target != null && (!gunner["target_alive"] || gunner.target_alive())
        let aimed = live && turret.aim(target.point)
        trip.burst = trip.burst + dt
        if trip.burst >= TURRET_BURST + TURRET_PAUSE { trip.burst = trip.burst - TURRET_BURST - TURRET_PAUSE }
        turret.trigger(aimed && trip.burst < TURRET_BURST)
    }
    // One turret shot: it lands if it passes close to the target with no
    // cover in between (as the raiders' own shots).
    fn gunner_shot(pose) {
        let trip = state.trip
        if !trip || !alive(trip.gunner) || !trip.gunner.target || !trip.gunner["player_hit"] { return }
        let s = pose.translation
        let p = trip.gunner.target.point
        let f = forward(pose.rotation_quat_xyzw)
        let d = [p[0] - s[0], p[1] - s[1], p[2] - s[2]]
        let along = d[0] * f[0] + d[1] * f[1] + d[2] * f[2]
        if along <= 0.0 { return }
        let off = [d[0] - f[0] * along, d[1] - f[1] * along, d[2] - f[2] * along]
        if off[0] * off[0] + off[1] * off[1] + off[2] * off[2] >= TURRET_HALF_WIDTH * TURRET_HALF_WIDTH { return }
        let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        let hit = Physics.raycast(s, d, distance)
        if hit && hit.distance <= distance - TURRET_COVER_MARGIN { return }
        trip.gunner.player_hit(TURRET_POINTS)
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

    // When the fleet retires the truck (wrecked, fallen out of bounds), end
    // the trip at once: its riders' frames ride the chassis, which the fleet
    // removes a few frames later, and a raider left on it would keep using
    // removed parts every frame.
    if fleet && truck_index != null && fleet["bind_riders_at"] {
        fleet.bind_riders_at(truck_index, {
            spawn = fn(truck, chassis) {}
            retire = fn() {
                let trip = state.trip
                if !trip { return }
                // Mid-jump to the platform: give them their feet back.
                for jump in trip.jumps {
                    if jump.slot.current == jump.target && jump.target.npc.velocity { jump.target.npc.locomotion.set_enabled(true) }
                }
                end("truck retired")
            }
        })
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
        if trip.gunner && !alive(trip.gunner) { drop_gunner(trip) }
        work_turret(trip, dt)
        if trip.phase == "board" {
            trip.elapsed = trip.elapsed + dt
            if trip.driver.current.seated() {
                if !truck.script_driver_active() { end("driver seated without the driver claim") return }
                trip.idle = 0.0
                trip.waited = trip.waited + dt
                let passenger_in = !trip.passenger || trip.passenger.current.seated()
                let gunner_in = !trip.gunner || trip.gunner.current.seated()
                if (passenger_in && gunner_in) || trip.waited >= RIDER_WAIT {
                    if !passenger_in {
                        leave(trip.passenger)
                        trip.passenger = null
                    }
                    if !gunner_in { drop_gunner(trip) }
                    truck.set_powered(true)
                    trip.phase = "drive"
                    let with = "alone"
                    if trip.gunner && trip.passenger { with = "with a gunner and a passenger" }
                    else if trip.gunner { with = "with a gunner" }
                    else if trip.passenger { with = "with a passenger" }
                    print("[raider_transport] driving " + with + " from route point " + trip.waypoint + " of " + len(route))
                }
            } else {
                trip.waited = 0.0
                // Prefer the passenger moving over; the gunner keeps the turret.
                let rider = null
                if trip.passenger && trip.passenger.current.seated() { rider = trip.passenger }
                else if trip.gunner && trip.gunner.current.seated() { rider = trip.gunner }
                if rider { trip.idle = trip.idle + dt } else { trip.idle = 0.0 }
                if rider && trip.idle >= DRIVER_WAIT { take_over(trip, rider) }
                else if trip.elapsed >= BOARD_TIMEOUT { end("driver never got in") }
            }
            return
        }
        if !truck.script_driver_active() { end("driver claim lost") return }
        if !trip.driver.current.seated() { end("driver left the seat") return }
        let pose = truck.world_trs()
        let here = pose.translation
        if patrol {
            for rider in [trip.driver, trip.gunner, trip.passenger] {
                if rider { rider.ride.ground_y = road_height(here) }
            }
            let input = patrol.drive(pose, dt)
            if input { truck.set_control_input(input) } else { end("patrol over") }
            return
        }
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
                release_turret(trip)
                leap(trip, trip.passenger, -0.65, here)
                leap(trip, trip.gunner, 0.0, here)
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
        else if trip.gunner == slot && trip.phase != "jump" { drop_gunner(trip) }
    }
    // Patrols: whether slot rides (or is boarding) the truck; whether it has
    // room for one more, standing where it waits; and taking that place.
    fn on_trip(slot) { return state.trip != null && riding(state.trip, slot) }
    fn crew_open() {
        let trip = state.trip
        if trip { return trip.phase == "board" && open_role(trip) != null }
        let pickup = squad_pickup()
        if !pickup || occupied(pickup.truck) { return false }
        return flat_squared(pickup.truck.world_trs().translation, route[0]) < 64.0
    }
    fn join(slot) {
        let trip = state.trip
        if trip {
            if crew_open() && !riding(trip, slot) { take_role(trip, slot, open_role(trip)) }
            return
        }
        if crew_open() {
            slot.truck_deployment = true
            begin_drive(slot, squad_pickup(), nearest_waypoint(route[0]))
        }
    }
    return { on_trip = on_trip crew_open = crew_open join = join stage_driver = stage_driver dispatch_driver = dispatch_driver respawn_at = respawn_at recruit = recruit tick = tick removing = removing }
}

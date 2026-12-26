import { f32, str, vec3 } from "types"
import { BOOST_SECONDS, BOOST_TOP, SILVER_FLIGHT_TOP } from "../characters/rocket_flight_equipment.mms"
import { station_place } from "./station_place.mms"
import { SUBWAY_SECTION, TRACK_LANE } from "../subway_station_platform.mms"

// Where raider Mittens go on Line 1 (subway_mitten_raiders' journey), and in
// what order of importance:
//   1. whoever is shooting at them, or a player in sight (the raiders' own
//      fighting: an order here only stands while there's nobody to fight);
//   2. the security room up the stairs from Bloor-Yonge, until every turret is theirs;
//   3. then, all but one who stays there, College's truck and its patrol
//      (line_truck_patrol.mms).
//
// They come out at Union. If the train is there or nearly, they ride it;
// otherwise they run up the tunnel on the track it doesn't use, hopping
// between platforms and tracks. In the tunnels they fly on their leg rockets,
// at FLY_THROTTLE of a player's top speed: from one station's end to the next,
// landing to run through the station, or to fight.
//
// options: line (ttc_line_1's result), control (subway_control_state), truck
// (college_truck's result).
type LineMittenJourneyOptions = { line: any, control: any, truck: any }

let ROOM = "bloor_yonge"
let TRUCK = "college"
let TRACKBED = SUBWAY_SECTION.slab_top
let LANE_X = -SUBWAY_SECTION.track_x
// The way past Union is on the train's own track; it crosses to the other
// one over this many metres after Union's flare.
let CROSS_OVER = 30.0
// Flying: the speed (built up as a player's is, over BOOST_SECONDS, from
// FLY_START), braking (m/s^2) down to FLY_LAND to land, the height of their
// feet over the trackbed, the climb (m/s), the shortest flight worth taking
// off for, and how long without orders (they're fighting) before landing.
let FLY_THROTTLE = 0.75
let FLY_SPEED = SILVER_FLIGHT_TOP * FLY_THROTTLE
let FLY_START = FLY_SPEED / BOOST_TOP
let FLY_ACCEL = (FLY_SPEED - FLY_START) / BOOST_SECONDS
let FLY_BRAKE = 8.0
let FLY_LAND = 3.0
let FLY_HEIGHT = 0.8
let FLY_CLIMB = 2.5
let FLY_LEAST = 25.0
let FLY_UNASKED = 0.8
// They wait on the platform for a train this close; else they go on foot.
let TRAIN_NEAR = 900.0
// And step in front of one only this far off.
let TRAIN_CLEAR = 80.0
let HOP_SECONDS = 1.1
let HOP_HEIGHT = 1.1
let THINK_SECONDS = 0.5
// Bloor-Yonge's wing upstairs: nothing of it is lower than this (Line 2
// is), and over the platforms only it is higher than this.
let WING_FLOOR = -2.5
let OVERHEAD = 4.5

fn flat(a: vec3, b: vec3) -> f32 {
    let dx = a[0] - b[0]
    let dz = a[2] - b[2]
    return Math.sqrt(dx * dx + dz * dz)
}

export fn line_mitten_journey(options: LineMittenJourneyOptions) -> any {
    let line = options.line
    let track = line.track
    // Union to Bloor-Yonge: nobody goes further.
    let stops = []
    let places = []
    let room_stop = 0
    let truck_stop = 0
    for stop in line.stops {
        if len(stops) > 0 && stops[len(stops) - 1].id == ROOM { break }
        if stop.id == ROOM { room_stop = len(stops) }
        if stop.id == TRUCK { truck_stop = len(stops) }
        stops.push(stop)
        places.push(station_place(stop))
    }
    let union = stops[0]
    // To the security room and back to the platform, and up from Line 2.
    let way_in = []
    let way_out = []
    let from_line_2 = []
    for p in line.security.way { way_in.push(places[room_stop].point(p[0], p[1], p[2])) }
    let room_edge = stops[room_stop].track_x + TRACK_LANE / 2.0
    for i in range(len(way_in)) { way_out.push(way_in[len(way_in) - 1 - i]) }
    let below = line.security.line_2.walk
    for i in range(len(below)) {
        let p = below[len(below) - 1 - i]
        from_line_2.push(places[room_stop].point(p[0], p[1], p[2]))
    }
    way_out.push(places[room_stop].point(room_edge + 1.6, 0.0, line.security.way[0][2]))

    let state = { slots = [] transport = null consoles = null guard = null think = 0.0 now = 0.0 hops = [] flights = [] }

    fn edge(i: f32) -> f32 { return stops[i].track_x + TRACK_LANE / 2.0 }
    fn half(i: f32) -> f32 {
        if i == 0 { return 45.0 }
        return stops[i].platform_half
    }
    // Which part of the line a point is in: { index (a stop, or -1), area
    // ("east" or "west" platform, "track", "wing": up the stairs from
    // Bloor-Yonge, "line_2": down the others, or "tunnel"),
    // local }.
    fn where(here: vec3) -> any {
        let r = places[room_stop].local(here)
        if Math.abs(r[0]) < 95.0 && Math.abs(r[2]) < 90.0 && r[1] > -30.0 {
            let stairs = line.security.line_2.stairs
            if r[1] < WING_FLOOR || (r[0] > stairs.x0 + 0.1 && r[0] < stairs.x1 && r[2] > stairs.z0 && r[2] < stairs.z1 && r[1] < stairs.top) {
                return { index = room_stop area = "line_2" local = r }
            }
            if r[1] > OVERHEAD || r[0] > stops[room_stop].east_wall + 0.1 {
                return { index = room_stop area = "wing" local = r }
            }
        }
        for i in range(len(stops)) {
            let p = places[i].local(here)
            if Math.abs(p[2]) > half(i) || Math.abs(p[0]) > 16.0 { continue }
            let area = "track"
            if p[1] > -0.7 {
                if p[0] > edge(i) - 0.2 { area = "east" }
                else if p[0] < 0.2 - edge(i) && i > 0 { area = "west" }
            }
            return { index = i area = area local = p }
        }
        return { index = -1 area = "tunnel" local = r }
    }

    // ---- The lane they run along, by the train track's distance. ----
    fn lane_at(d: f32) -> vec3 {
        let f = track.frame(d)
        let p = f[0]
        let yaw = 2.0 * Math.atan2(f[1][1], f[1][3])
        let past = Math.clamp((Math.abs(d - union.d) - union.length / 2.0) / CROSS_OVER, 0.0, 1.0)
        let off = 2.0 * LANE_X * past
        return [p[0] + Math.cos(yaw) * off, TRACKBED, p[2] - Math.sin(yaw) * off]
    }
    fn lane_distance(at: any, here: vec3) -> f32 {
        if at.index >= 0 { return stops[at.index].d + at.local[2] }
        // A tunnel they didn't run into (off the truck, say): the nearest
        // point, coarsely then closely.
        let best = union.d
        let step = 40.0
        let from = union.d
        let to = stops[room_stop].d
        for pass in range(2) {
            let nearest = null
            let d = from
            while d <= to {
                let distance = flat(here, lane_at(d))
                if nearest == null || distance < nearest {
                    nearest = distance
                    best = d
                }
                d = d + step
            }
            from = best - 40.0
            to = best + 40.0
            step = 4.0
        }
        return best
    }

    // ---- Flying the tunnels on their leg rockets, along the same lane. ----
    // Where the tunnel at d ends going `way`: at the next station's flare (d
    // itself when d is inside a station).
    fn tunnel_end(d: f32, way: f32) -> f32 {
        let end = null
        for stop in stops {
            let reach = stop.length / 2.0
            if Math.abs(stop.d - d) < reach { return d }
            let to = stop.d - way * reach
            if (to - d) * way > 0.0 && (end == null || (end - to) * way > 0.0) { end = to }
        }
        if end == null { return d }
        return end
    }
    fn way_to(d: f32, goal: f32) -> f32 {
        if stops[goal].d < d { return -1.0 }
        return 1.0
    }
    fn take_off(slot: any, i: f32, here: vec3, d: f32, way: f32) -> bool {
        let end = tunnel_end(d, way)
        if (end - d) * way < FLY_LEAST { return false }
        let cruise = slot.current.cruise
        if !cruise || !cruise.begin() { return false }
        let lane = lane_at(d)
        slot.path = null
        slot.flight = { slot = slot target = slot.current d = d way = way end = end speed = FLY_START
            altitude = Math.max(here[1] - TRACKBED, 0.0) height = FLY_HEIGHT + 0.2 * i
            aside = [here[0] - lane[0], here[2] - lane[2]] time = 0.0 unasked = 0.0 landing = false }
        state.flights.push(slot.flight)
        return true
    }
    // Down as soon as it can brake, to run or fight from there.
    fn land(one: any) {
        if one.landing { return }
        one.landing = true
        let run_out = Math.max(one.speed * one.speed - FLY_LAND * FLY_LAND, 0.0) / (2.0 * FLY_BRAKE) + 1.0
        if (one.end - one.d) * one.way > run_out { one.end = one.d + one.way * run_out }
    }
    // One frame of a flight; false once it's over.
    fn fly(one: any, dt: f32) -> bool {
        let slot = one.slot
        if slot.current != one.target || !one.target.alive() { return false }
        one.time = one.time + dt
        // No orders: it has somebody to fight.
        one.unasked = one.unasked + dt
        if one.unasked > FLY_UNASKED { land(one) }
        let left = Math.max((one.end - one.d) * one.way, 0.0)
        let most = Math.sqrt(FLY_LAND * FLY_LAND + 2.0 * FLY_BRAKE * left)
        one.speed = Math.min(Math.min(one.speed + FLY_ACCEL * dt, FLY_SPEED), most)
        let step = Math.min(one.speed * dt, left)
        one.d = one.d + one.way * step
        left = left - step
        let up = Math.min(one.height, 0.05 + left * 0.15)
        one.altitude = one.altitude + Math.clamp(up - one.altitude, -FLY_CLIMB * dt, FLY_CLIMB * dt)
        // From where it took off over into the lane.
        let aside = Math.max(1.0 - one.time, 0.0)
        let at = lane_at(one.d)
        let to = [at[0] + one.aside[0] * aside, TRACKBED + one.altitude, at[2] + one.aside[1] * aside]
        if !one.target.cruise.to(to) { return false }
        if left > 0.01 { return true }
        one.target.cruise.stop()
        return false
    }
    fn advance_flights(dt: f32) {
        if len(state.flights) == 0 { return }
        Profile.begin("raiders.flights")
        let going = []
        for one in state.flights {
            if fly(one, dt) {
                going.push(one)
                continue
            }
            // Running on from here (a new body has its own flight, or none).
            if one.slot["flight"] == one {
                one.slot.flight = null
                one.slot.lane_d = one.d
                one.slot.lane_seen = state.now
            }
        }
        state.flights = going
        Profile.end("raiders.flights")
    }

    fn run_lane(slot: any, i: f32, at: any, here: vec3, goal: f32) -> any {
        if slot["lane_d"] == null || slot.lane_seen < state.now - 2.0 { slot.lane_d = lane_distance(at, here) }
        slot.lane_seen = state.now
        let way = way_to(slot.lane_d, goal)
        if at.area == "tunnel" && take_off(slot, i, here, slot.lane_d, way) { return null }
        for k in range(3) {
            if flat(here, lane_at(slot.lane_d)) < 2.5 { slot.lane_d = slot.lane_d + way * 3.0 }
        }
        return { walk = lane_at(slot.lane_d) }
    }

    // ---- Along points on the floors (to the security room and back). ----
    fn follow(slot: any, key: str, points: any, here: vec3) -> any {
        if !slot["path"] || slot.path.key != key {
            let best = null
            let start = 0
            for i in range(len(points)) {
                let score = flat(here, points[i]) + Math.abs(here[1] - points[i][1]) * 4.0
                if best == null || score < best {
                    best = score
                    start = i
                }
            }
            if start + 1 < len(points) && flat(here, points[start + 1]) < flat(points[start], points[start + 1]) { start = start + 1 }
            slot.path = { key = key index = start }
        }
        let path = slot.path
        let to = points[path.index]
        let last = path.index == len(points) - 1
        if flat(here, to) < 0.9 && Math.abs(here[1] - to[1]) < 1.6 {
            if last { return null }
            path.index = path.index + 1
            to = points[path.index]
        }
        return { walk = to }
    }

    // ---- The train. ----
    fn heads_for(status: any, index: f32, goal: f32) -> bool {
        let way = status.direction
        if index == 0 { way = 1.0 }
        return (goal > index && way > 0.0) || (goal < index && way < 0.0)
    }
    // Standing at (open) or coming to stop `index`, then on toward goal.
    fn train_due(index: f32, goal: f32) -> bool {
        let status = line.train.status()
        if status.held || status.stop != index || !heads_for(status, index, goal) { return false }
        return status.open || (status.phase != "dwell" && Math.abs(status.d - stops[index].d) < TRAIN_NEAR)
    }
    fn train_clear(index: f32) -> bool {
        return Math.abs(line.train.status().d - stops[index].d) > TRAIN_CLEAR
    }
    fn goal_of(slot: any) -> f32 {
        if slot["goal"] == null { return room_stop }
        return slot.goal
    }
    fn boards(slot: any, i: f32, feet: vec3) -> bool {
        if slot["hop"] { return false }
        let at = where(feet)
        let goal = goal_of(slot)
        return at.area == "east" && at.index != goal && train_due(at.index, goal) && line.train.status().open
    }
    fn alights(slot: any, i: f32, feet: vec3) -> any {
        let status = line.train.status()
        if !status.open || status.stop >= len(stops) { return null }
        let goal = goal_of(slot)
        if status.stop != goal && heads_for(status, status.stop, goal) { return null }
        let z = Math.clamp(places[status.stop].local(feet)[2], 3.0 - half(status.stop), half(status.stop) - 3.0)
        return places[status.stop].point(edge(status.stop) + 1.2, 0.05, z)
    }

    // ---- Hops between a platform and a track, or clean across both. ----
    fn hop(slot: any, index: f32, here: vec3, from: vec3, to: vec3) -> any {
        if flat(here, from) > 0.8 { return { walk = from } }
        if !train_clear(index) { return { walk = from } }
        let npc = slot.current.npc
        if npc.velocity {
            npc.velocity.reset()
            npc.locomotion.set_enabled(false)
        }
        slot.hop = true
        slot.lane_d = null
        slot.path = null
        state.hops.push({ slot = slot target = slot.current from = here to = to time = 0.0 })
        return null
    }
    fn advance_hops(dt: f32) {
        if len(state.hops) == 0 { return }
        let going = []
        for one in state.hops {
            let same = one.slot.current == one.target
            if !same {
                one.slot.hop = null
                continue
            }
            let npc = one.target.npc
            one.time = one.time + dt
            let u = Math.min(one.time / HOP_SECONDS, 1.0)
            let alive = one.target.alive()
            if alive {
                let a = one.from
                let b = one.to
                npc.root.set_translation([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u + HOP_HEIGHT * 4.0 * u * (1.0 - u),
                    a[2] + (b[2] - a[2]) * u], "world")
            }
            if u < 1.0 && alive {
                going.push(one)
                continue
            }
            if npc.velocity {
                npc.velocity.reset()
                npc.locomotion.set_enabled(true)
            }
            one.slot.hop = null
        }
        state.hops = going
    }

    fn order(slot: any, i: f32, here: vec3, now: f32) -> any {
        if slot["hop"] || state.transport.on_trip(slot) { return null }
        state.now = now
        let goal = goal_of(slot)
        if slot["flight"] {
            slot.flight.unasked = 0.0
            // Wanted the other way now: down, and off again.
            if way_to(slot.flight.d, goal) != slot.flight.way { land(slot.flight) }
            return null
        }
        let at = where(here)
        if at.area == "wing" {
            if goal == room_stop { return follow(slot, "in", way_in, here) }
            return follow(slot, "out", way_out, here)
        }
        if at.area == "line_2" { return follow(slot, "line_2", from_line_2, here) }
        if at.area == "tunnel" { return run_lane(slot, i, at, here, goal) }
        let place = places[at.index]
        let out = edge(at.index)
        let reach = half(at.index) - 3.0
        let z = Math.clamp(at.local[2], -reach, reach)
        let lane_x = LANE_X
        if at.index == 0 { lane_x = union.track_x }
        if at.area == "east" {
            if at.index == goal {
                if goal == room_stop { return follow(slot, "in", way_in, here) }
                // Across to the truck, a little apart, behind it.
                z = 3.5 + 1.2 * i
                return hop(slot, at.index, here, place.point(out + 0.7, 0.0, z), place.point(-out - 0.9, 0.05, z))
            }
            slot.path = null
            if train_due(at.index, goal) { return { walk = place.point(out + 1.6, 0.0, 3.0 * i - 6.0) } }
            return hop(slot, at.index, here, place.point(out + 0.7, 0.0, z), place.point(lane_x, TRACKBED + 0.05, z))
        }
        if at.area == "west" {
            // By the truck: its crew call for whoever is here (tick).
            if at.index == goal { return null }
            return hop(slot, at.index, here, place.point(-out - 0.7, 0.0, z), place.point(lane_x, TRACKBED + 0.05, z))
        }
        // On the tracks in a station: up onto the platform they want, or on.
        if at.index != goal || Math.abs(at.local[2]) > reach { return run_lane(slot, i, at, here, goal) }
        let to = place.point(out + 0.9, 0.05, z)
        if goal == truck_stop { to = place.point(-out - 0.9, 0.05, z) }
        return hop(slot, at.index, here, place.point(lane_x, TRACKBED, z), to)
    }

    fn living(slot: any) -> bool { return slot.current != null && slot.current.alive() }
    fn in_room(slot: any) -> bool {
        return flat(slot.current.npc.root.world_trs().translation, way_in[len(way_in) - 1]) < 4.0
            && Math.abs(slot.current.npc.root.world_trs().translation[1] - way_in[len(way_in) - 1][1]) < 2.0
    }
    // Who keeps the security room: someone in it, else whoever is out.
    fn choose_guard() {
        if state.guard && living(state.guard) && !state.transport.on_trip(state.guard) { return }
        state.guard = null
        for slot in state.slots {
            if !living(slot) || state.transport.on_trip(slot) { continue }
            if !state.guard || (!slot.aboard && in_room(slot)) { state.guard = slot }
        }
    }
    fn assign() {
        choose_guard()
        let captured = state.consoles != null && state.consoles.captured()
        for slot in state.slots {
            if !slot.current { continue }
            let riding = state.transport.on_trip(slot)
            slot.truck_deployment = riding
            let goal = room_stop
            if riding || (captured && slot != state.guard && state.transport.crew_open()) { goal = truck_stop }
            slot.goal = goal
            if goal != truck_stop || riding || !living(slot) || slot.aboard || slot["hop"] { continue }
            let at = where(slot.current.npc.root.world_trs().translation)
            if at.index == truck_stop && at.area == "west" { state.transport.join(slot) }
        }
    }
    fn tick(dt: f32) {
        advance_hops(dt)
        advance_flights(dt)
        state.think = state.think + dt
        if state.think < THINK_SECONDS { return }
        state.think = 0.0
        Profile.begin("raiders.journey")
        assign()
        Profile.end("raiders.journey")
    }
    // Where they come out: on Union's east platform.
    fn spawns() -> any {
        let spots = []
        for i in range(4) { spots.push(places[0].point(union.east_wall - 1.8, 0.05, 11.0 + 1.6 * i)) }
        return spots
    }
    return { begin = fn(slots: any, transport: any, consoles: any) {
            state.slots = slots
            state.transport = transport
            state.consoles = consoles
        }
        order = order boards = boards alights = alights tick = tick spawns = spawns
        // Running along a tunnel they're never still for long.
        watch_stuck = fn(feet: vec3) -> bool { return where(feet).area == "tunnel" } }
}

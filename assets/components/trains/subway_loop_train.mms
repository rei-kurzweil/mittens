import { f32 } from "types"
import { subway_car } from "./subway_car.mms"
import { subway_line_length, subway_line_point, subway_line_station } from "../towns/subway_loop_layout.mms"

// A subway train shuttling along the Subway Station map's line
// (subway_loop_layout): from one end to the other and back, stopping at the
// station under the mountain each way and waiting at each end before it
// reverses.
//
// Each frame the controller moves the train's distance along the line and
// places every car on it by its own middle (straights and curves alike),
// turned along it. Riders on a car's carry deck follow the car however it
// moves. The speed cruises, brakes evenly to each stop, waits there, then
// pulls away.
//
// Two players: the host runs the train and sends its state (where it is
// along the line, which way it's going, its speed, and whether it's
// stopped) ten times a second and whenever it stops or starts; the peer
// follows, carrying on at the last speed between samples.
//
// options:
//   name, layout, cars (2), speed (cruising m/s, 9), dwell (s at the
//   station, 12), end_dwell (s at each end, 8), socket and host (for two
//   players; host true runs it, false follows), line (another track: {
//   length, station (s of its stop, or null for none: it starts at the west
//   end and only stops at the ends), rail_y (world height of the rail tops),
//   point(s) ([x, z, yaw] s metres from its west end, as subway_line_point) };
//   default the Subway Station's line from layout)
// Returns { root, connect(group, address), disconnect(), tick(dt),
// position(), on_strike(listener), on_front_strike(position, hit), speed(), cars() ([{ root, length, width,
// floor_top }], east car first: ride by attaching to a car's root),
// stopped_at() ("East", "Central", "West" or null while moving: where it
// stands now, as at the start, at Central), on_stop(listener(where)) (where
// one of those as it stops, null as it pulls away; on both machines, as the
// events) }; attach
//
// Events: its root sends the DataEvents "TrainArrived_East_Station",
// "TrainArrived_Central_Station" or "TrainArrived_West_Station" as it comes
// to a stop there, and "TrainDeparted_Eastbound" or "TrainDeparted_Westbound"
// as it pulls away (heading toward the East or the West end), on both
// machines (the following one when the host's samples
// say so): on(train.root, "DataEvent", fn(event) { ... }). It starts
// standing at Central without an arrival: ask stopped_at().
// root, and with a socket call connect when the peer joins, disconnect when
// they leave and tick every frame. It starts standing at the station, about
// to head east.
let ACCELERATION = 1.1
let BRAKE_DISTANCE = 40.0
let CRAWL = 0.6
let STOP_WITHIN = 0.25
let GAP = 0.6

type SubwayLoopTrainOptions = {
    name: str
    layout: any
    cars?: f32   // default 2
    speed?: f32   // default 9.0
    dwell?: f32   // default 12.0
    end_dwell?: f32   // default 8.0
    line?: any   // default the layout's line
    host?: bool   // default true
    socket?: any
}

export fn subway_loop_train(options: SubwayLoopTrainOptions) -> any {
    let name = options.name
    let layout = options.layout
    let count = 2
    if options["cars"] != null { count = options.cars }
    let cruise = 9.0
    if options["speed"] != null { cruise = options.speed }
    let dwell = 12.0
    if options["dwell"] != null { dwell = options.dwell }
    let end_dwell = 8.0
    if options["end_dwell"] != null { end_dwell = options.end_dwell }
    let line = options["line"]
    if line == null {
        line = { length = subway_line_length(layout) station = subway_line_station(layout) rail_y = layout.rail_y
            point = fn(s) { return subway_line_point(layout, s) } }
    }
    let station = line.station
    let total = line.length

    let root = T { name = name }
    let cars = []
    let spacing = 15.0 + GAP
    // Each car carries a sensor round its body: what drives or slides into
    // it (a pickup, say) is reported to on_strike listeners, on the machine
    // running the train (not while following the host).
    let strikes = { listeners = [] front = [] }
    let stops = { listeners = [] }
    let car_info = []
    let net = { host = options["host"] != false out = null following = false elapsed = 0.0 urgent = false }
    fn watch_strikes(sensor: any, index: f32) {
        on(sensor, "ZoneEntered", fn(event) {
            if net.following { return }
            for listener in strikes.listeners { listener(event, index) }
        })
    }
    for i in range(count) {
        let car = subway_car({ name = name + "_car_" + i })
        spacing = car.length + GAP
        let sensor = Zone.cube([car.width / 2.0 + 0.1, 1.9, car.length / 2.0 + 0.2]).enable_events() { name = name + "_car_" + i + "_strike_zone" }
        let sensor_spot = T.position(0.0, 1.9, 0.0) { sensor }
        car.root.attach(sensor_spot)
        watch_strikes(sensor, i)
        root.attach(car.root)
        cars.push(car.root)
        car_info.push(car)
    }
    // The train's middle stays this far from each end of the track.
    let reach = count * spacing / 2.0
    let state = { s = station direction = 1.0 phase = "dwell" timer = dwell speed = 0.0 target = station }
    // No station: start at the west end.
    if station == null {
        state.s = reach
        state.timer = end_dwell
        state.target = reach
    }
    let kind = { s: f32, direction: f32, speed: f32, stopped: f32 }
    fn send() {
        if !net.out || !net.out.ready() { return }
        let stopped = 0.0
        if state.phase == "dwell" { stopped = 1.0 }
        net.out.write({ s = state.s direction = state.direction speed = state.speed stopped = stopped })
        net.urgent = false
    }
    // The stop it's at: the central station, or the east end (further along
    // the line, where it heads first) or the west end.
    fn stop_name() -> str {
        if station == null {
            if state.s > total / 2.0 { return "East" }
            return "West"
        }
        if Math.abs(state.s - station) < 1.0 { return "Central" }
        if state.s > station { return "East" }
        return "West"
    }
    // Where it stands (null while moving): "East", "Central" or "West".
    let announced = { at = stop_name() }
    fn announce(where: any) {
        if where != null { emit_data(root, "TrainArrived_" + where + "_Station") }
        else if announced.at != null {
            if state.direction > 0.0 { emit_data(root, "TrainDeparted_Eastbound") } else { emit_data(root, "TrainDeparted_Westbound") }
        }
        announced.at = where
        for listener in stops.listeners { listener(where) }
    }
    fn next_target() -> f32 {
        if state.direction > 0.0 {
            if station != null && station > state.s + 1.0 { return station }
            return total - reach
        }
        if station != null && station < state.s - 1.0 { return station }
        return reach
    }
    fn nose(s: f32) -> vec4 {
        let car = car_info[0]
        let at = line.point(s + state.direction * (count - 1) * spacing / 2.0)
        let dx = Math.sin(at[2]) * state.direction
        let dz = Math.cos(at[2]) * state.direction
        return [at[0] + dx * car.length / 2.0, at[1] + dz * car.length / 2.0, dx, dz]
    }
    fn check_front(previous: f32) {
        if len(strikes.front) == 0 || state.speed < 0.5 || previous == state.s { return }
        let from = nose(previous)
        let to = nose(state.s)
        let car = car_info[0]
        for struck in strikes.front {
            let p = struck.position()
            if !p || p[1] < line.rail_y - 0.65 || p[1] >= line.rail_y + car.roof_top - 0.08 { continue }
            let before = (p[0] - from[0]) * from[2] + (p[2] - from[1]) * from[3]
            let after = (p[0] - to[0]) * to[2] + (p[2] - to[1]) * to[3]
            let side = (p[0] - to[0]) * to[3] - (p[2] - to[1]) * to[2]
            if before > 0.22 && after <= 0.22 && Math.abs(side) < car.width / 2.0 + 0.22 { struck.hit() }
        }
    }
    fn place() {
        for i in range(count) {
            // The first car is the east one.
            let at = line.point(state.s + ((count - 1) / 2.0 - i) * spacing)
            cars[i].update_transform([at[0], line.rail_y, at[1]], [0.0, at[2], 0.0], [1.0, 1.0, 1.0])
        }
    }
    place()
    on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        let previous = state.s
        // Following the host: carry on between its samples.
        if net.following {
            if state.phase != "dwell" {
                state.s = Math.clamp(state.s + state.direction * state.speed * dt, reach, total - reach)
                place()
                check_front(previous)
            }
            return
        }
        if state.phase == "dwell" {
            state.speed = 0.0
            state.timer = state.timer - dt
            if state.timer > 0.0 { return }
            // At an end, turn round.
            if state.s >= total - reach - 1.0 { state.direction = -1.0 }
            if state.s <= reach + 1.0 { state.direction = 1.0 }
            state.target = next_target()
            state.phase = "run"
            net.urgent = true
            announce(null)
        }
        let ahead = (state.target - state.s) * state.direction
        let want = cruise
        if ahead < BRAKE_DISTANCE {
            want = cruise * Math.sqrt(Math.clamp(ahead, 0.0, BRAKE_DISTANCE) / BRAKE_DISTANCE)
            if want < CRAWL { want = CRAWL }
        }
        if ahead < STOP_WITHIN {
            state.s = state.target
            state.phase = "dwell"
            state.timer = dwell
            if station == null || state.target != station { state.timer = end_dwell }
            state.speed = 0.0
            net.urgent = true
            place()
            announce(stop_name())
            return
        }
        if want > state.speed {
            state.speed = state.speed + ACCELERATION * dt
            if state.speed > want { state.speed = want }
        } else { state.speed = want }
        state.s = state.s + state.direction * state.speed * dt
        place()
        check_front(previous)
    })
    fn connect(group: any, address: any) {
        if !options["socket"] { return }
        if net.host {
            net.out = options.socket.publish(name + ".state").to(address).type(kind)
            group.attach(net.out)
            net.urgent = true
            return
        }
        let incoming = options.socket.subscribe(name + ".state").from(address).type(kind)
        group.attach(incoming)
        net.following = true
        on(incoming, "UdpSample", fn(sample) {
            if !net.following { return }
            let value = sample.value
            state.s = value.s
            state.direction = value.direction
            state.speed = value.speed
            state.phase = "run"
            if value.stopped > 0.5 { state.phase = "dwell" }
            place()
            // The host's stops and departures, as events here too.
            let stopped = state.phase == "dwell"
            if stopped != (announced.at != null) {
                if stopped { announce(stop_name()) } else { announce(null) }
            }
        })
    }
    fn disconnect() {
        net.out = null
        // Alone again: run it from where it is.
        if net.following {
            net.following = false
            state.target = next_target()
        }
    }
    fn tick(dt: f32) {
        if !net.out { return }
        net.elapsed = net.elapsed + dt
        if net.urgent || net.elapsed >= 0.1 {
            net.elapsed = 0.0
            send()
        }
    }
    return { root = root connect = connect disconnect = disconnect tick = tick
        // Something entered a car: listener(event, car_index) (ZoneEntered's
        // event), on the machine running the train.
        on_strike = fn(listener) { strikes.listeners.push(listener) }
        on_front_strike = fn(position, hit) { strikes.front.push({ position = position hit = hit }) }
        nose_direction = fn() { let at = nose(state.s) return [at[2], at[3]] }
        // Its speed along the line, m/s.
        speed = fn() { return state.speed }
        cars = fn() { return car_info }
        stopped_at = fn() { return announced.at }
        on_stop = fn(listener) { stops.listeners.push(listener) }
        // Where the train's middle is: [x, z, yaw].
        position = fn() { return line.point(state.s) } }
}

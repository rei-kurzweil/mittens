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
// options:
//   name, layout, cars (2), speed (cruising m/s, 9), dwell (s at the
//   station, 12), end_dwell (s at each end, 8)
// Returns { root }; attach root. It starts standing at the station, about to
// head east.
let ACCELERATION = 1.1
let BRAKE_DISTANCE = 40.0
let CRAWL = 0.6
let STOP_WITHIN = 0.25
let GAP = 0.6

export fn subway_loop_train(options) {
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
    let station = subway_line_station(layout)
    let total = subway_line_length(layout)

    let root = T { name = name }
    let cars = []
    let spacing = 15.0 + GAP
    for i in range(count) {
        let car = subway_car({ name = name + "_car_" + i })
        spacing = car.length + GAP
        root.attach(car.root)
        cars.push(car.root)
    }
    // The train's middle stays this far from each end of the track.
    let reach = count * spacing / 2.0
    let state = { s = station direction = 1.0 phase = "dwell" timer = dwell speed = 0.0 target = station }
    fn next_target() {
        if state.direction > 0.0 {
            if station > state.s + 1.0 { return station }
            return total - reach
        }
        if station < state.s - 1.0 { return station }
        return reach
    }
    fn place() {
        for i in range(count) {
            // The first car is the east one.
            let at = subway_line_point(layout, state.s + ((count - 1) / 2.0 - i) * spacing)
            cars[i].update_transform([at[0], layout.rail_y, at[1]], [0.0, at[2], 0.0], [1.0, 1.0, 1.0])
        }
    }
    place()
    on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        if state.phase == "dwell" {
            state.speed = 0.0
            state.timer = state.timer - dt
            if state.timer > 0.0 { return }
            // At an end, turn round.
            if state.s >= total - reach - 1.0 { state.direction = -1.0 }
            if state.s <= reach + 1.0 { state.direction = 1.0 }
            state.target = next_target()
            state.phase = "run"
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
            if state.target != station { state.timer = end_dwell }
            state.speed = 0.0
            place()
            return
        }
        if want > state.speed {
            state.speed = state.speed + ACCELERATION * dt
            if state.speed > want { state.speed = want }
        } else { state.speed = want }
        state.s = state.s + state.direction * state.speed * dt
        place()
    })
    return { root = root }
}

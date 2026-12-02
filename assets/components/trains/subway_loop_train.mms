import { subway_car } from "./subway_car.mms"
import { subway_loop_length, subway_loop_point } from "../towns/subway_loop_layout.mms"

// A subway train going round the Subway Station map's loop
// (subway_loop_layout) and stopping at the station on its north straight.
//
// Each frame the controller moves the train's distance along the loop and
// places every car on the loop by its own middle (straights and half
// circles alike), turned along it. Riders on a car's carry deck follow the
// car however it moves. The speed cruises, brakes evenly to a stop with the
// train's middle at the station, waits dwell seconds, then pulls away.
//
// options:
//   name, layout, cars (2), speed (cruising m/s, 9), dwell (s, 12),
//   start (metres along the loop to begin at; default the station, so it
//   begins standing at the platform)
// Returns { root }; attach root.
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
    let station = layout.straight_half
    let total = subway_loop_length(layout)

    let root = T { name = name }
    let cars = []
    let spacing = 15.0 + GAP
    for i in range(count) {
        let car = subway_car({ name = name + "_car_" + i })
        spacing = car.length + GAP
        root.attach(car.root)
        cars.push(car.root)
    }
    let state = { s = station phase = "dwell" timer = dwell speed = 0.0 leaving = false }
    if options["start"] != null {
        state.s = options.start
        state.phase = "run"
    }
    fn place() {
        for i in range(count) {
            // The first car leads.
            let at = subway_loop_point(layout, state.s + ((count - 1) / 2.0 - i) * spacing)
            cars[i].update_transform([at[0], layout.rail_y, at[1]], [0.0, at[2], 0.0], [1.0, 1.0, 1.0])
        }
    }
    place()
    on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        let ahead = station - state.s
        ahead = ahead - total * Math.floor(ahead / total)
        if state.phase == "dwell" {
            state.speed = 0.0
            state.timer = state.timer - dt
            if state.timer <= 0.0 {
                state.phase = "run"
                state.leaving = true
            }
            return
        }
        // Past halfway round, look for the station again.
        if state.leaving && ahead < total / 2.0 { state.leaving = false }
        let want = cruise
        if !state.leaving && ahead < BRAKE_DISTANCE {
            want = cruise * Math.sqrt(ahead / BRAKE_DISTANCE)
            if want < CRAWL { want = CRAWL }
            if ahead < STOP_WITHIN {
                state.phase = "dwell"
                state.timer = dwell
                state.speed = 0.0
                return
            }
        }
        if want > state.speed {
            state.speed = state.speed + ACCELERATION * dt
            if state.speed > want { state.speed = want }
        } else { state.speed = want }
        state.s = state.s + state.speed * dt
        place()
    })
    return { root = root }
}

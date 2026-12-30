import { f32, str, vec3 } from "types"
import { ui_unlit_material } from "../materials/ui_unlit.mms"

// The truck's speedometer: a partial ring from 0 to 100 km/h with the speeds
// that matter marked, a pointer riding the ring and the speed in the middle.
// It lies in its local XY plane facing +Z, 22 cm across.
//   velocity()   the truck's linear velocity (m/s), while simulated here
//   following()  true while a peer simulates it: velocity() is then zero, so
//                the speed comes from how far position() moves
// Runs only while set_active(true). Speeds past 100 pin the pointer; the
// number keeps counting.
type PickupSpeedometerOptions = { velocity: any, following: any, position: any }

let RADIUS = 0.11
let BAND = 0.010
let FULL_SCALE = 100.0
// Residential streets, city streets, main roads, flat out (about 94 km/h).
let MARKS = [0.0, 30.0, 50.0, 80.0, 100.0]
// The ring is open at the bottom: 210 degrees round clockwise to -30.
let START = Math.pi * 7.0 / 6.0
let SWEEP = Math.pi * 4.0 / 3.0
let NUMBER_SIZE = 0.026
let LABEL_SIZE = 0.014
// A followed truck's pose arrives 20 times a second: measure over several.
let FOLLOW_WINDOW = 0.25
// Faster than any truck: a respawn or a reset, not driving.
let JUMP_SPEED = 80.0

fn angle_at(kmh: f32) -> f32 {
    return START - SWEEP * Math.clamp(kmh / FULL_SCALE, 0.0, 1.0)
}

// Text starts at its top left and every column is one `size` wide.
fn text_origin(text: str, center: vec3, size: f32) -> vec3 {
    return [center[0] - len(text) * size / 2.0, center[1] + size / 2.0, center[2]]
}

fn label(text: str, center: vec3, size: f32) -> any {
    let at = text_origin(text, center, size)
    return T.position(at[0], at[1], at[2]).scale(size, size, size) {
        Text { text C.rgba(0.80, 0.90, 0.88, 1.0) }
    }
}

fn mark(kmh: f32) -> any {
    let angle = angle_at(kmh)
    let reach = RADIUS - 0.038
    let text = "" + Math.round(kmh)
    return T {
        name = "pickup_speedometer_mark_" + text
        T.rotation(0.0, 0.0, angle) {
            T.position(RADIUS - 0.011, 0.0, 0.002).scale(0.022, 0.004, 0.001) {
                R.cube() { C.rgba(0.95, 0.97, 0.92, 1.0) }
            }
        }
        label(text, [Math.cos(angle) * reach, Math.sin(angle) * reach, 0.002], LABEL_SIZE)
    }
}

export fn pickup_speedometer(options: PickupSpeedometerOptions) -> any {
    let readout = Text { name = "pickup_speedometer_readout" "0" }
    let number_at = text_origin("0", [0.0, 0.004, 0.002], NUMBER_SIZE)
    let number = T.position(number_at[0], number_at[1], number_at[2]).scale(NUMBER_SIZE, NUMBER_SIZE, NUMBER_SIZE) {
        readout
    }
    let pointer = T.rotation(0.0, 0.0, START) {
        name = "pickup_speedometer_pointer"
        T.position(RADIUS - 0.016, 0.0, 0.004).scale(0.036, 0.006, 0.001) {
            R.cube() { C.rgba(1.0, 0.36, 0.10, 1.0) }
        }
    }
    let root = T {
        name = "pickup_speedometer"
        ui_unlit_material()
        Raycastable.disabled()
        Selectable.off()
        T.position(0.0, 0.0, -0.002).scale(RADIUS * 2.1, RADIUS * 2.1, 1.0) {
            R.circle_2d() { C.rgba(0.030, 0.038, 0.045, 1.0) }
        }
        T {
            name = "pickup_speedometer_ring"
            R.partial_annulus_2d(RADIUS - BAND, RADIUS, START - SWEEP, SWEEP, 48) { C.rgba(0.30, 0.62, 0.66, 1.0) }
        }
        for kmh in MARKS { mark(kmh) }
        label("km/h", [0.0, -0.034, 0.002], 0.011)
        pointer
        number
    }
    let state = { tick = null shown = 0.0 target = 0.0 angle = START text = "0" from = null elapsed = 0.0 }

    fn draw() {
        let angle = angle_at(state.shown)
        if Math.abs(angle - state.angle) > 0.002 {
            state.angle = angle
            pointer.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, angle])
        }
        let text = "" + Math.round(state.shown)
        if text != state.text {
            if len(text) != len(state.text) {
                number.update_transform(text_origin(text, [0.0, 0.004, 0.002], NUMBER_SIZE))
            }
            state.text = text
            readout.set_text(text)
        }
    }
    // Speed over the ground, in km/h.
    fn ground_speed(dx: f32, dz: f32) -> f32 {
        return Math.sqrt(dx * dx + dz * dz) * 3.6
    }
    fn measure(dt: f32) {
        if !options.following() {
            state.from = null
            let velocity = options.velocity()
            state.target = ground_speed(velocity[0], velocity[2])
            return
        }
        state.elapsed = state.elapsed + dt
        if state.from != null && state.elapsed < FOLLOW_WINDOW { return }
        let at = options.position()
        if state.from != null {
            let speed = ground_speed(at[0] - state.from[0], at[2] - state.from[2]) / state.elapsed
            if speed < JUMP_SPEED * 3.6 { state.target = speed }
        }
        state.from = at
        state.elapsed = 0.0
    }
    fn set_active(active: bool) {
        root.set_rendered(active)
        if !active {
            if state.tick { state.tick.bypass(true) }
            return
        }
        state.from = null
        state.target = 0.0
        measure(0.0)
        state.shown = state.target
        draw()
        if state.tick == null {
            state.tick = on_global("FrameTick", fn(event) {
                measure(event.dt_sec)
                state.shown = state.shown + (state.target - state.shown) * Math.clamp(event.dt_sec * 10.0, 0.0, 1.0)
                draw()
            })
        }
        state.tick.bypass(false)
    }
    root.set_rendered(false)
    return { root = root set_active = set_active }
}

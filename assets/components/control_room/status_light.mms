import { gaussian_glow_material, glow_point, keep_shared } from "../materials/glow_splat.mms"

// A small status light with a gaussian glow: green on watch (mode 0),
// yellow with someone noticed (1), red when attacking (2). Each pulses the
// same way (bright, fading, blinking back on, holding, fading), faster as it
// escalates. Every light shares one glow material: one instanced draw for
// all of them. Colours are touched only when the mode or the quantised
// brightness changes.
// status_light(name, radius) returns { root, update(mode, dt) } (call
// update each frame from something that already ticks).
let COLORS = [[0.25, 1.0, 0.35], [1.0, 0.82, 0.15], [1.0, 0.15, 0.10]]
// One cycle in this many seconds, by mode.
let PERIODS = [2.4, 1.2, 0.6]
let shared = { glow = null }

// Brightness through one cycle (phase 0 to 1): starts bright and fades,
// stays low, blinks back on, holds, fades.
fn pulse(phase) {
    if phase < 0.35 { return 1.0 - 0.85 * phase / 0.35 }
    if phase < 0.45 { return 0.15 }
    if phase < 0.5 { return 0.15 + 0.85 * (phase - 0.45) / 0.05 }
    if phase < 0.8 { return 1.0 }
    return 1.0 - 0.85 * (phase - 0.8) / 0.2
}

export fn status_light(name, radius) {
    if shared.glow == null { shared.glow = keep_shared(gaussian_glow_material(1.6)) }
    let green = COLORS[0]
    let bulb = T.scale(radius, radius, radius) {
        R.sphere() { Material(MaterialDefinition.toon()) EM.on().intensity(2.0) C.rgba(green[0], green[1], green[2], 1.0) }
    }
    let halo = T {
        shared.glow
        glow_point(radius * 6.0, [green[0], green[1], green[2], 1.0])
    }
    let root = T { name = name Raycastable.disabled() bulb halo }
    let state = { bulb = bulb.query("renderable") halo = halo.query("renderable") time = 0.0 mode = -1 level = -1.0 }
    fn update(mode, dt) {
        state.time = state.time + dt
        let period = PERIODS[mode]
        let phase = (state.time % period) / period
        let level = Math.floor(pulse(phase) * 12.0 + 0.5) / 12.0
        if mode == state.mode && level == state.level { return }
        state.mode = mode
        state.level = level
        let c = COLORS[mode]
        let lit = 0.3 + 0.7 * level
        if state.bulb { state.bulb.set_color([c[0] * lit, c[1] * lit, c[2] * lit, 1.0]) }
        if state.halo { state.halo.set_color([c[0], c[1], c[2], level]) }
    }
    return { root = root update = update }
}

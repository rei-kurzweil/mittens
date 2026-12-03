import { ui_unlit_material } from "../materials/ui_unlit.mms"
import { gaussian_glow_material, glow_rect, keep_shared } from "../materials/glow_splat.mms"

// A truck's damage at a glance: a top-down outline of its parts (the
// parts' rectangles from damage.readout_parts(), wheels drawn over the
// body), each outline glowing in its colour:
//   blue intact; green, yellow, red as it takes damage; flashing red and
//   black when about to stop working; black (no glow) once it has.
// The glow brightens with the damage taken. Front of the truck is up; the
// readout lies in its local XY plane facing +Z, `height` metres tall.
// It reads the parts' integrity four times a second, only while active,
// and touches colours only when they change.
// truck_damage_readout(damage, { height }) returns { root, set_active(on) }.
let BLUE = [0.30, 0.60, 1.00]
let GREEN = [0.35, 0.95, 0.45]
let YELLOW = [1.00, 0.85, 0.20]
let RED = [1.00, 0.18, 0.12]
let BLACK = [0.04, 0.04, 0.05]
// Within this much (as a fraction of a part's working range) of failing,
// it flashes.
let CRITICAL = 0.15
let LINE = 0.045
let GLOW_RADIUS = 0.10

let shared = { unlit = null glow = null }
fn materials() {
    if shared.unlit == null {
        shared.unlit = keep_shared(ui_unlit_material())
        shared.glow = keep_shared(gaussian_glow_material(1.4))
    }
    return shared
}

// The band a part is in: 0 blue, 1 green, 2 yellow, 3 red, 4 critical
// (flashing), 5 dead.
fn band(fraction, dead) {
    if fraction <= dead { return 5 }
    if fraction >= 0.999 { return 0 }
    let left = (fraction - dead) / (1.0 - dead)
    if left <= CRITICAL { return 4 }
    if left > 0.66 { return 1 }
    if left > 0.33 { return 2 }
    return 3
}

fn band_color(value, flash_on) {
    if value == 0 { return BLUE }
    if value == 1 { return GREEN }
    if value == 2 { return YELLOW }
    if value == 3 { return RED }
    if value == 4 {
        if flash_on { return RED }
        return BLACK
    }
    return BLACK
}

export fn truck_damage_readout(damage, options) {
    let height = 0.14
    if options && options["height"] != null { height = options.height }
    // The truck is about 4.7 m long from grille to tailgate.
    let scale = height / 4.7
    let mats = materials()
    let parts = damage.readout_parts()
    let views = []
    let halos = []
    let outlines = []
    // Line thickness and glow reach, from the readout's size.
    let t = height * 0.012
    let reach = height * 0.06
    for i in range(len(parts)) {
        let part = parts[i]
        let r = part.rect
        // Top-down: chassis x to the right, chassis -z (forward) up.
        let w = (r[2] - r[0]) * scale
        let h = (r[3] - r[1]) * scale
        let cx = (r[0] + r[2]) / 2.0 * scale
        let cy = -(r[1] + r[3]) / 2.0 * scale
        // Later parts (the wheels) a hair in front, over the body's lines.
        let z = i * 0.0002
        let halo = T.position(cx, cy, z - 0.002) {
            glow_rect(w, h, reach, [BLUE[0], BLUE[1], BLUE[2], 0.3])
        }
        let outline = T.position(cx, cy, z) {
            name = "truck_damage_readout_" + part.name
            for side in [-1.0, 1.0] {
                T.position(0.0, side * (h - t) / 2.0, 0.0).scale(w, t, t) {
                    R.cube() { C.rgba(BLUE[0], BLUE[1], BLUE[2], 1.0) }
                }
                T.position(side * (w - t) / 2.0, 0.0, 0.0).scale(t, h, t) {
                    R.cube() { C.rgba(BLUE[0], BLUE[1], BLUE[2], 1.0) }
                }
            }
        }
        halos.push(halo)
        outlines.push(outline)
        views.push({ part = part lines = outline.query_all("renderable") halo = halo.query("renderable")
            band = -1 glow = -1.0 })
    }
    // Every halo shares the glow material: one instanced draw, each halo's
    // colour its own instance colour. The outlines share the unlit one.
    let root = T {
        name = "truck_damage_readout"
        Raycastable.disabled()
        T { name = "truck_damage_readout_glow" mats.glow for halo in halos { halo } }
        T { name = "truck_damage_readout_lines" mats.unlit for outline in outlines { outline } }
    }
    let state = { elapsed = 0.0 flash = false tick = null active = false }

    fn refresh() {
        state.flash = !state.flash
        for view in views {
            let fraction = view.part.integrity.fraction()
            let value = band(fraction, view.part.dead)
            // Stopped working for another reason (rear wheels taken by the bed).
            if view.part["is_dead"] && view.part.is_dead() { value = 5 }
            // Brighter the more it's taken; none once it's dead.
            let glow = 0.0
            if value < 5 { glow = 0.30 + 0.70 * Math.clamp(1.0 - fraction, 0.0, 1.0) }
            glow = Math.floor(glow * 10.0 + 0.5) / 10.0
            if value != view.band || value == 4 || glow != view.glow {
                let c = band_color(value, state.flash)
                for line in view.lines { line.set_color([c[0], c[1], c[2], 1.0]) }
                if view.halo { view.halo.set_color([c[0], c[1], c[2], glow]) }
                view.band = value
                view.glow = glow
            }
        }
    }
    fn set_active(shown) {
        state.active = shown
        if shown {
            refresh()
            if state.tick == null {
                state.tick = on_global("FrameTick", fn(event) {
                    state.elapsed = state.elapsed + event.dt_sec
                    if state.elapsed < 0.25 { return }
                    state.elapsed = 0.0
                    refresh()
                })
            }
            state.tick.bypass(false)
        } else if state.tick {
            state.tick.bypass(true)
        }
        root.set_rendered(shown)
    }
    set_active(false)
    return { root = root set_active = set_active }
}

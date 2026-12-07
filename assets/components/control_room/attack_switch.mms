import { anime_surface } from "../materials/anime_surface.mms"
import { gaussian_glow_material, glow_rect, keep_shared } from "../materials/glow_splat.mms"

// A small grey box on the desk with one square red button, raised a little,
// under a mostly clear hinged cover. No label: the button says OFF or ON
// (through the cover), and glows red only while on. The control room puts
// one beside each keyboard; it's the switch that lets the turrets shoot
// players (the control state's attack_players).
//
// Pointing and clicking (XR trigger or mouse) the cover swings it open or
// shut about its back edge; with the cover open, clicking the button flips
// it. This only draws and reports: the caller decides (the shared control
// state) and then sets the cover and the light.
//
// The origin is under the middle of its base on the desk; the cover's hinge
// is at the back (-Z), the button's text reads from +Z (the user).
// options: name.
// Returns { root, cover (on(cover, "Click", ...)), button (the same),
// set_cover(open), set_on(on), cover_open(), dispose() }.
let BASE = [0.14, 0.03, 0.14]
let BUTTON = [0.07, 0.018, 0.07]
let COVER = [0.11, 0.045, 0.11]
// How far the cover swings back, and how long it takes.
let OPEN_ANGLE = 1.9
let SWING_SECONDS = 0.35
let RED_OFF = [0.42, 0.05, 0.05]
let RED_ON = [1.0, 0.12, 0.08]
let GLOW = [1.0, 0.15, 0.10, 0.9]

let shared = { glow = null }
fn glow_material() {
    if !shared.glow { shared.glow = keep_shared(gaussian_glow_material(1.8)) }
    return shared.glow
}

export fn attack_switch(options) {
    let name = "attack_switch"
    if options && options["name"] != null { name = options.name }
    let material = anime_surface()
    let top = BASE[1]
    let caption = Text { "OFF" C.rgba(0.95, 0.92, 0.90, 1.0) Unlit {} }
    // Lit: a brighter, emissive shell just over the button, and a red halo
    // over it; both hidden while off.
    let lit = T.position(0.0, top + BUTTON[1] / 2.0, 0.0).scale(BUTTON[0] + 0.002, BUTTON[1] + 0.002, BUTTON[2] + 0.002) {
        Raycastable.disabled()
        R.cube() { material C.rgba(RED_ON[0], RED_ON[1], RED_ON[2], 1.0) EM.on().intensity(1.2) }
    }
    let halo = T.position(0.0, top + BUTTON[1] + 0.004, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0) {
        name = name + "_glow"
        Raycastable.disabled()
        glow_material()
        glow_rect(BUTTON[0], BUTTON[2], 0.03, GLOW)
    }
    let button = T.position(0.0, top + BUTTON[1] / 2.0, 0.0) {
        name = name + "_button"
        T.scale(BUTTON[0], BUTTON[1], BUTTON[2]) {
            R.cube() {
                material C.rgba(RED_OFF[0], RED_OFF[1], RED_OFF[2], 1.0)
                Raycastable.click_only() { interaction_priority(180) }
            }
        }
        // On the button's top, reading from the user's side.
        T.position(-0.018, BUTTON[1] / 2.0 + 0.0015, 0.008).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.018, 0.018, 0.018) {
            Raycastable.disabled()
            caption
        }
    }
    // The cover hangs from its hinge on the base's back edge; closed it sits
    // on the base over the button, open it's swung up and back.
    let cover = T.position(0.0, top, -COVER[2] / 2.0) {
        name = name + "_cover"
        T.position(0.0, COVER[1] / 2.0, COVER[2] / 2.0).scale(COVER[0], COVER[1], COVER[2]) {
            R.cube() {
                C.rgba(0.88, 0.94, 1.0, 1.0) Opacity.opacity(0.22)
                Raycastable.click_only() { interaction_priority(190) }
            }
        }
    }
    let root = T {
        name = name
        T.position(0.0, top / 2.0, 0.0).scale(BASE[0], BASE[1], BASE[2]) {
            R.cube() { material C.rgba(0.55, 0.56, 0.58, 1.0) Raycastable.disabled() }
        }
        button
        lit
        halo
        cover
    }
    lit.set_rendered(false)
    halo.set_rendered(false)

    // The cover swings toward where it should be, ticking only while moving.
    let state = { open = false progress = 0.0 mover = null }
    fn place_cover() {
        cover.update_transform([0.0, top, -COVER[2] / 2.0], [-OPEN_ANGLE * state.progress, 0.0, 0.0], [1.0, 1.0, 1.0])
    }
    state.mover = on(world, "FrameTick", fn(event) {
        let step = event.dt_sec / SWING_SECONDS
        if state.open { state.progress = state.progress + step } else { state.progress = state.progress - step }
        if state.progress >= 1.0 {
            state.progress = 1.0
            state.mover.bypass(true)
        }
        if state.progress <= 0.0 {
            state.progress = 0.0
            state.mover.bypass(true)
        }
        place_cover()
    })
    state.mover.bypass(true)
    fn set_cover(open) {
        if open == state.open { return }
        state.open = open
        state.mover.bypass(false)
    }
    fn set_on(on) {
        lit.set_rendered(on)
        halo.set_rendered(on)
        if on { caption.set_text("ON") } else { caption.set_text("OFF") }
    }
    return {
        root = root cover = cover button = button set_cover = set_cover set_on = set_on
        cover_open = fn() { return state.open }
        // Before removing it: stop its ticking.
        dispose = fn() { state.mover.remove() }
    }
}

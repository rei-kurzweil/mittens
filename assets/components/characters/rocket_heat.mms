import { ui_unlit_material } from "../materials/ui_unlit.mms"

// Keep the existing sustained-thrust and passive cooling rates. A full
// overheat always vents for two seconds, including after landing.
export let ROCKET_HEAT_SECONDS = 16.59
export let ROCKET_COOLDOWN_SECONDS = 2.0
let PASSIVE_COOLING_SECONDS = 4.6

export fn rocket_heat() {
    let state = { level = 0.0 cooldown = 0.0 }
    state.step = fn(thrust, dt) {
        if state.cooldown > 0.0 {
            state.cooldown = Math.max(0.0, state.cooldown - dt)
            if state.cooldown <= 0.000001 {
                state.cooldown = 0.0
                state.level = 0.0
            }
        } else if thrust {
            state.level = Math.min(1.0, state.level + dt / ROCKET_HEAT_SECONDS)
            if state.level >= 1.0 { state.cooldown = ROCKET_COOLDOWN_SECONDS }
        } else {
            state.level = Math.max(0.0, state.level - dt / PASSIVE_COOLING_SECONDS)
        }
    }
    return state
}

export fn rocket_heat_bar() {
    let material = ui_unlit_material()
    let blue = [0.18, 0.55, 1.0, 1.0]
    let dark_blue = [0.06, 0.17, 0.49, 1.0]
    let bright_red = [1.0, 0.12, 0.16, 1.0]
    let dark_red = [0.36, 0.025, 0.04, 1.0]
    let state = { display = null fill = null fill_mesh = null warning = null warning_mesh = null shown = -1.0 flash = -1.0 }
    let root = T { name = "rocket_heat_bar" T { material } }
    fn make_display() {
        let fill_mesh = R.cube() { material C.rgba(blue[0], blue[1], blue[2], 1.0) }
        let fill = T { name = "rocket_heat_fill" fill_mesh }
        let warning_mesh = R.cube() { material C.rgba(bright_red[0], bright_red[1], bright_red[2], 1.0) }
        let warning = T.position(2.4, 0.0, 0.065).scale(4.8, 0.44, 0.09) {
            name = "rocket_heat_warning"
            warning_mesh
        }
        state.fill = fill
        state.fill_mesh = fill_mesh
        state.warning = warning
        state.warning_mesh = warning_mesh
        return T {
            name = "rocket_heat_display"
            Raycastable.disabled()
            Selectable.off()
            T.position(0.0, 0.0, -0.12).scale(10.0, 1.0, 0.08) {
                R.cube() { material C.rgba(0.54, 0.74, 0.98, 1.0) }
            }
            T.position(0.0, 0.0, -0.06).scale(9.6, 0.60, 0.08) {
                R.cube() { material C.rgba(0.025, 0.065, 0.13, 1.0) }
            }
            T.position(-5.0, 1.32, 0.12) {
                Text.sdf(true) { "ROCKETS" font_size(0.65) C.rgba(0.54, 0.74, 0.98, 1.0) Unlit {} }
            }
            fill
            warning
        }
    }
    root.show = fn(level, cooldown) {
        if !state.display {
            state.display = make_display()
            root.attach(state.display)
            state.shown = -1.0
            state.flash = -2.0
            if root.restack { root.restack() }
        }
        let flash = -1.0
        if cooldown > 0.0 { flash = Math.floor(cooldown * 4.0) % 2 }
        if flash != state.flash {
            state.flash = flash
            state.warning.set_rendered(flash >= 0.0)
            if flash >= 0.0 {
                state.fill_mesh.set_color(dark_blue)
                if flash == 0.0 { state.warning_mesh.set_color(bright_red) }
                else { state.warning_mesh.set_color(dark_red) }
            } else { state.fill_mesh.set_color(blue) }
        }
        let fraction = level
        if cooldown > 0.0 { fraction = 0.5 }
        if Math.abs(fraction - state.shown) < 0.005 && (fraction != 0.0 || state.shown == 0.0) { return }
        state.shown = fraction
        let width = 9.6 * fraction
        state.fill.set_rendered(width > 0.0)
        if width > 0.0 {
            state.fill.update_transform([-4.8 + width / 2.0, 0.0, 0.065], [0.0, 0.0, 0.0], [width, 0.44, 0.09])
        }
    }
    root.hide = fn() {
        if !state.display { return }
        state.display.remove_subtree()
        state.display = null
        state.fill = null
        state.fill_mesh = null
        state.warning = null
        state.warning_mesh = null
        if root.restack { root.restack() }
    }
    root.showing = fn() { return state.display != null }
    return root
}

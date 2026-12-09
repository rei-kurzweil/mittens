import { f32 } from "types"

let INNER_RADIUS = 0.16
let OUTER_RADIUS = 0.36
let CURSOR_TRAVEL = 0.125
let DEADZONE = 0.24
let TURN = 2.0 * Math.pi

let halo_definition = MaterialDefinition(MaterialBase.splat())
    .fragment("assets/shaders/splat-annular-sector.frag")
    .inputs({ inner_ratio: f32, half_sweep: f32 })

fn tint(rgb, strength) {
    return [rgb[0] * strength, rgb[1] * strength, rgb[2] * strength, 1.0]
}

fn wheel_segment(preset, angle, sweep) {
    let surface = R.partial_annulus_2d(INNER_RADIUS, OUTER_RADIUS, angle - sweep / 2.0, sweep, 32) {
        C.rgba(preset.color[0] * 0.23, preset.color[1] * 0.23, preset.color[2] * 0.23, 1.0)
    }
    let label_radius = (INNER_RADIUS + OUTER_RADIUS) / 2.0
    let font_size = 0.023
    let label_x = Math.cos(angle) * label_radius - len(preset.label) * font_size / 2.0
    let label_y = Math.sin(angle) * label_radius + font_size / 2.0
    let root = T {
        name = "emote_" + preset.id
        surface
        T.position(label_x, label_y, 0.004).scale(font_size, font_size, 1.0) {
            Text.sdf(true) { preset.label C.rgba(0.96, 0.97, 1.0, 1.0) }
        }
    }
    return { root = root surface = surface }
}

// The caller mounts the root and owns opening, confirmation and cancellation.
// Pass a nonempty clockwise list of presets, starting at the top.
// A gamepad supplies RightStick events; otherwise call aim([x, y]) directly.
export fn emote_wheel(presets, on_select, gamepad) {
    let count = len(presets)
    assert(count > 0, "emote_wheel requires at least one preset")
    let step = TURN / count
    let sweep = step * 0.91
    let segments = []
    for index in range(count) {
        let angle = Math.pi / 2.0 - index * step
        segments.push(wheel_segment(presets[index], angle, sweep))
    }

    let halo_mesh = R.octagon() { C.rgba(0.0, 0.0, 0.0, 0.0) }
    let halo = T.position(0.0, 0.0, 0.002).scale(2.0 * OUTER_RADIUS, 2.0 * OUTER_RADIUS, 0.032) {
        Material(halo_definition).inputs({ inner_ratio = INNER_RADIUS / OUTER_RADIUS half_sweep = sweep / 2.0 })
        halo_mesh
    }
    let cursor = T.position(0.0, 0.0, 0.006).scale(0.028, 0.028, 1.0) {
        name = "emote_cursor"
        R.circle_2d() { C.rgba(0.96, 0.97, 1.0, 1.0) }
    }
    let root = T {
        name = "emote_wheel"
        Raycastable.disabled()
        Selectable.off()
        Unlit {}
        halo
        T.scale(0.29, 0.29, 1.0) {
            R.circle_2d() { C.rgba(0.035, 0.047, 0.070, 1.0) }
        }
        for segment in segments { segment.root }
        cursor
    }
    let state = { selected = null }

    fn highlight(index) {
        if state.selected == index { return }
        if state.selected != null {
            segments[state.selected].surface.set_color(tint(presets[state.selected].color, 0.23))
        }
        state.selected = index
        if index == null {
            halo_mesh.set_color([0.0, 0.0, 0.0, 0.0])
            return
        }

        let rgb = presets[index].color
        segments[index].surface.set_color(tint(rgb, 0.52))
        halo.update_transform([0.0, 0.0, 0.002], [0.0, 0.0, Math.pi / 2.0 - index * step])
        halo_mesh.set_color([rgb[0], rgb[1], rgb[2], 0.38])
    }

    fn aim(value) {
        let x = value[0]
        let y = value[1]
        let magnitude = Math.sqrt(x * x + y * y)
        let travel = CURSOR_TRAVEL / Math.max(1.0, magnitude)
        cursor.update_transform([x * travel, y * travel, 0.006])
        if magnitude < DEADZONE {
            highlight(null)
            return
        }

        // atan2(x, y) measures clockwise from up. Round to the nearest slot.
        let angle = Math.atan2(x, y)
        let index = (Math.floor(angle / step + 0.5) + count) % count
        highlight(index)
    }

    fn confirm() {
        if state.selected == null { return false }
        on_select(presets[state.selected])
        return true
    }

    if gamepad != null {
        on(gamepad, "XrAxisChanged", fn(event) {
            if event.control == "RightStick" { aim(event.value) }
        })
    }

    return { root = root aim = aim confirm = confirm selected = fn() { return state.selected } }
}

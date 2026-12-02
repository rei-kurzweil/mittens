import { ui_unlit_material } from "./materials/ui_unlit.mms"

// Stack it under the health bar (health.add_stacked). Integrity is in [0, 100].
export fn shield_hud() {
    let material = ui_unlit_material()
    let state = { display = null fill = null }
    let events = T {}
    // Rooftop combat scenes run at 120 BPM. Playing again replaces the timeout.
    let timer = Animation.paused().length(10.0) {
        Keyframe.at(0.0) {}
        Keyframe.at(10.0) { emit_data(events, "HideShields") }
    }
    let root = T {
        events
        timer
        // Keep the shared material alive while the display is hidden.
        T { material }
    }
    on(events, "DataEvent", fn(event) {
        if event == "HideShields" && state.display {
            state.display.remove_subtree()
            state.display = null
            state.fill = null
            if root.restack { root.restack() }
        }
    })
    fn make_display() {
        let fill = T { name = "shield_bar_fill" R.cube() { material C.rgba(0.16, 0.48, 1.0, 1.0) } }
        state.fill = fill
        return T {
            name = "shield_bar"
            Raycastable.disabled()
            Selectable.off()
            T.position(0.0, 0.0, -0.12).scale(10.0, 1.0, 0.08) {
                R.cube() { material C.rgba(0.60, 0.76, 1.0, 1.0) }
            }
            T.position(0.0, 0.0, -0.06).scale(9.6, 0.60, 0.08) {
                R.cube() { material C.rgba(0.03, 0.06, 0.15, 1.0) }
            }
            // As high over the bar as the health bar's title.
            T.position(-5.0, 1.32, 0.12) {
                Text.sdf(true) { name = "shield_bar_label" "SHIELDS" font_size(0.65) C.rgba(0.60, 0.76, 1.0, 1.0) Unlit {} }
            }
            fill
        }
    }
    root.showing = fn() { return state.display != null }
    root.set_integrity = fn(integrity, damaged) {
        if damaged {
            if !state.display {
                state.display = make_display()
                root.attach(state.display)
                if root.restack { root.restack() }
            }
            timer.play()
        }
        if state.fill {
            let width = 9.6 * Math.clamp(integrity / 100.0, 0.0, 1.0)
            state.fill.update_transform([-4.8 + width / 2.0, 0.0, 0.065],
                [0.0, 0.0, 0.0], [width, 0.44, 0.09])
        }
    }
    return root
}

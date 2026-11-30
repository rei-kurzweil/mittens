// The caller supplies the roster and owns avatar construction and selection.
let UNIT_SCALE = 0.06

fn avatar_button(choice, on_select) {
    let button = T {
        name = "avatar_picker_" + choice.id
        Raycastable.click_only() { interaction_priority(180.0) }
        Style {
            display("flex") width(6.5) height(3.6)
            text_align("center") vertical_align("middle")
            font_size(0.68)
            background_color([0.88, 0.81, 0.66, 1.0]) background_z(0.01)
        }
        // The layout background supplies a single hit surface under the whole label.
        T.position(0.0, 0.0, 0.03) { Raycastable.disabled() Text.sdf(true) { choice.label } }
    }
    on(button, "Click", fn(event) { on_select(choice.id) })
    return button
}

export fn avatar_picker_panel(options) {
    let status = Text.sdf(true) { name = "avatar_picker_status" options.status }
    let panel_width = 1.6
    for choice in options.choices { panel_width = panel_width + 6.95 }
    let content = T {
        Style {
            display("flex") flex_direction("column") width(panel_width)
            padding(0.8) row_gap(0.55)
            background_color([0.98, 0.95, 0.84, 1.0]) background_z(-0.02)
            color([0.12, 0.10, 0.16, 1.0])
        }
        T {
            Style { display("block") width(100%) height(1.25) font_size(0.82) }
            T.position(0.0, 0.0, 0.03) { Text.sdf(true) { "Your avatar" } }
        }
        T {
            Style { display("flex") flex_direction("row") width(100%) gap(0.45) }
            for choice in options.choices { avatar_button(choice, options.on_select) }
        }
        T {
            Style { display("block") width(100%) height(1.45) font_size(0.60) }
            T.position(0.0, 0.0, 0.03) { status }
        }
    }
    let panel = T {
        name = options.root_name
        Selectable.off()
        Unlit {}
        LayoutRoot {
            available_width(panel_width)
            unit_scale(UNIT_SCALE)
            content
        }
    }
    return { root = panel width = panel_width * UNIT_SCALE set_status = fn(text) { status.set_text(text) } }
}

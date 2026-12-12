import { info_panel } from "../ui/info_panel.mms"

fn theme_content(options) {
    let labels = []

    fn refresh() {
        let current = options.get_theme()
        for entry in labels {
            let text = "  " + entry.theme.label
            if entry.theme.id == current { text = "> " + entry.theme.label }
            entry.label.set_text(text)
        }
    }

    fn theme_option(theme) {
        let label = Text.sdf(true) {
            name = "launcher_theme_label_" + theme.id
            if theme.id == options.get_theme() { "> " + theme.label } else { "  " + theme.label }
        }
        let row = T {
            name = "launcher_theme_option_" + theme.id
            Option {}
            Grabbable.off()
            Raycastable.click_only() { interaction_priority(180.0) }
            Style {
                display("flex") width(100%) height(2.7)
                align_items("center") padding_xy(0.7, 0.0)
                background_color([0.89, 0.83, 0.73, 1.0]) background_z(0.01)
            }
            T.position(0.0, 0.0, 0.03) { Raycastable.disabled() label }
        }
        labels.push({ theme = theme label = label })
        on(row, "Click", fn(event) {
            options.select_theme(theme.id)
            refresh()
        })
        return row
    }

    return T {
        name = "launcher_theme_options"
        Selection { name = "launcher_theme_selection" visual_feedback(false) }
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.35) }
        for theme in options.themes { theme_option(theme) }
    }
}

export fn launcher_theme_panel(options) {
    return info_panel({
        root_name = options.root_name
        material = options.material
        title = "Theme"
        sdf = true
        width_gu = 12.0
        unit_scale = 0.07
        content_factory = fn() { return theme_content(options) }
    })
}

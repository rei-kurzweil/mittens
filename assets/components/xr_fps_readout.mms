// Small XR frame-rate readout: the smoothed number with a static "fps" label.
// RendererStats rebuilds only the number's glyphs; the label is built once.
// Mount it inside an existing hud() display so it adds no spring of its own.
// Position is in metres relative to that display. Beside the rooftop
// player's health bar (0.043 m tall), [0.24, 0.0215, 0.0] lines it up.
export fn xr_fps_readout(position) {
    return T.position(position[0], position[1], position[2]).scale(0.0625, 0.0625, 0.0625) {
        name = "xr_fps_readout"
        Raycastable.disabled()
        Selectable.off()
        LayoutRoot {
            available_width(10.0)
            T {
                name = "xr_fps_number_box"
                Style { display("inline-block") }
                RendererStats {
                    camera_target("Xr")
                    update_interval_sec(0.5)
                    smoothing(0.85)
                    color([1.0, 1.0, 1.0, 1.0])
                    emissive(true)
                    sdf(true)
                }
            }
            T {
                name = "xr_fps_label_box"
                Style { display("inline-block") margin_left(0.25) }
                Text.sdf(true) { name = "xr_fps_label" "fps" font_size(0.5) C.rgba(1.0, 1.0, 1.0, 1.0) }
            }
        }
    }
}

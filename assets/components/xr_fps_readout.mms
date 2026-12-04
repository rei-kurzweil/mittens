// Small XR frame-rate readout: the smoothed number with a static "fps" label,
// and above it where a frame's time goes, once a second, in milliseconds per
// frame (Performance.get_timings_per_frame): GPU, scripts (MMS callbacks
// and keyframes) and render prep plus recording (the CPU's share of
// drawing). RendererStats rebuilds only the number's glyphs; the label is
// built once.
// Mount it inside an existing hud() display so it adds no spring of its own.
// Position is in metres relative to that display. Beside the rooftop
// player's health bar (0.043 m tall), [0.24, 0.0215, 0.0] lines it up.
fn tenths(value) {
    return "" + Math.floor(value * 10.0 + 0.5) / 10.0
}

export fn xr_fps_readout(position) {
    let timings = Text.sdf(true) { name = "xr_frame_timings" "gpu --  scripts --  render --  ms" font_size(0.5) C.rgba(1.0, 1.0, 1.0, 1.0) }
    let clock = { since = 0.0 }
    on(world, "FrameTick", fn(event) {
        clock.since = clock.since + event.dt_sec
        if clock.since < 1.0 { return }
        clock.since = 0.0
        let t = Performance.get_timings_per_frame()
        let gpu = "--"
        if t["gpu_ms"] != null { gpu = tenths(t.gpu_ms) }
        timings.set_text("gpu " + gpu + "  scripts " + tenths(t.script_ms) + "  render " + tenths(t.prep_ms + t.record_ms) + "  ms")
    })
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
        T.position(0.0, 0.9, 0.0) { Raycastable.disabled() timings }
    }
}

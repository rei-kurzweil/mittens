// Small XR frame-rate readout: the smoothed number with a static "fps" label,
// and above it a narrow column (kept out of the middle of the view), top to
// bottom: a title bar, the world's components, how many renderables are
// drawn, then where a frame's time goes in milliseconds per frame
// (Performance.get_timings_per_frame), one figure a line: GPU, scripts (MMS
// callbacks and keyframes) and render (prep plus recording, the CPU's share
// of drawing). Below the number are its controls, clicked with a pointer:
//   - "1 s" / "1 min" (radio options): the last second's figures, refreshed
//     every second, or the last minute's average, refreshed every minute;
//   - "hide 1 min": hides the readout for a minute. Hidden, it asks for
//     nothing, so GPU timing stops too (it lapses 2.5 s after the last ask).
// A looping one-second clip drives it: no script runs between ticks.
// A small title bar on top drags it about in the HUD's plane (pointer and
// trigger): down in front to read it, back up out of the way.
// RendererStats rebuilds only the fps number's glyphs; labels are built once.
// Mount it inside an existing hud() display so it adds no spring of its own.
// Position is in metres relative to that display. Beside the rooftop
// player's health bar (0.043 m tall), [0.24, 0.0215, 0.0] lines it up.
let BEATS_PER_SECOND = 2.0
let SNOOZE_SECONDS = 60
let WHITE = [1.0, 1.0, 1.0, 1.0]
let OPTION_BACK = [0.12, 0.13, 0.16, 0.85]
let FIELDS = ["gpu_ms", "script_ms", "prep_ms", "record_ms"]
// The column is laid out downward from its top, rows of fixed height so the
// top can sit just clear of the fps number.
let COLUMN_WIDTH = 7.0
let TITLE_HEIGHT = 0.9
let ROW_HEIGHT = 0.65
let ROWS = 5
let COLUMN_TOP = TITLE_HEIGHT + ROW_HEIGHT * ROWS + 0.35

fn tenths(value) {
    return "" + Math.floor(value * 10.0 + 0.5) / 10.0
}

fn ms_text(label, value) {
    if value == null { return label + " -- ms" }
    return label + " " + tenths(value) + " ms"
}

// One line of the column.
fn row(text) {
    return T {
        Raycastable.disabled()
        Style { display("flex") align_items("center") width(COLUMN_WIDTH) height(ROW_HEIGHT) padding_xy(0.35, 0.0) }
        text
    }
}

fn line(name, initial) {
    return Text.sdf(true) { name = name initial font_size(0.42) C.rgba(WHITE[0], WHITE[1], WHITE[2], WHITE[3]) }
}

// A clickable row: a radio Option inside the Selection, or a plain button.
fn control(name, label, radio) {
    return T {
        name = name
        if radio { Option {} }
        Grabbable.off()
        Raycastable.click_only() { interaction_priority(150.0) }
        Style {
            display("inline-block") height(1.1) padding_xy(0.35, 0.0) margin_right(0.25)
            align_items("center") font_size(0.45) color(WHITE)
            background_color(OPTION_BACK) background_z(-0.01)
        }
        T.position(0.0, 0.0, 0.02) {
            Raycastable.disabled()
            Text.sdf(true) { label font_size(0.45) C.rgba(WHITE[0], WHITE[1], WHITE[2], WHITE[3]) }
        }
    }
}

export fn xr_fps_readout(position) {
    let components = line("xr_world_components", "components --")
    let drawn = line("xr_world_drawn", "drawn -- / --")
    let gpu_line = line("xr_frame_gpu", "gpu -- ms")
    let script_line = line("xr_frame_scripts", "scripts -- ms")
    let render_line = line("xr_frame_render", "render -- ms")
    let title_text = Text.sdf(true) { name = "xr_fps_readout_title_text" "Performance" font_size(0.45) C.rgba(WHITE[0], WHITE[1], WHITE[2], WHITE[3]) }
    fn show_timings(gpu, scripts, render) {
        gpu_line.set_text(ms_text("gpu", gpu))
        script_line.set_text(ms_text("scripts", scripts))
        render_line.set_text(ms_text("render", render))
    }
    // mode: "second" or "minute". minute: weighted sums over the seconds so
    // far (each second's per-frame ms times its frames). snooze: seconds of
    // hiding left.
    let state = { mode = "second" snooze = 0 seconds = 0 frames = 0.0 gpu_frames = 0.0 sums = { gpu_ms = 0.0 script_ms = 0.0 prep_ms = 0.0 record_ms = 0.0 } }
    fn clear_minute() {
        state.seconds = 0
        state.frames = 0.0
        state.gpu_frames = 0.0
        for field in FIELDS { state.sums[field] = 0.0 }
    }
    let per_second = control("xr_timings_every_second", "1 s", true)
    let per_minute = control("xr_timings_every_minute", "1 min", true)
    let hide = control("xr_timings_hide", "hide 1 min", false)
    let body = T {
        name = "xr_fps_readout_body"
        // Only the controls take pointer clicks (their own Raycastable).
        Raycastable.disabled()
        LayoutRoot {
            available_width(10.0)
            T {
                name = "xr_fps_number_box"
                Style { display("inline-block") }
                RendererStats {
                    camera_target("Xr")
                    update_interval_sec(0.5)
                    smoothing(0.85)
                    color(WHITE)
                    emissive(true)
                    sdf(true)
                }
            }
            T {
                name = "xr_fps_label_box"
                Style { display("inline-block") margin_left(0.25) }
                Text.sdf(true) { name = "xr_fps_label" "fps" font_size(0.5) C.rgba(WHITE[0], WHITE[1], WHITE[2], WHITE[3]) }
            }
        }
        T.position(0.0, -1.0, 0.0) {
            LayoutRoot {
                available_width(12.0)
                T {
                    name = "xr_timings_controls"
                    Style { display("block") width(100%) }
                    T {
                        name = "xr_timings_mode"
                        Selection { name = "xr_timings_mode_selection" }
                        Style { display("inline-block") }
                        per_second
                        per_minute
                    }
                    hide
                }
            }
        }
    }
    fn tick() {
        if state.snooze > 0 {
            state.snooze = state.snooze - 1
            if state.snooze == 0 { body.set_rendered(true) }
            return
        }
        let t = Performance.get_timings_per_frame()
        components.set_text("components " + t.components)
        drawn.set_text("drawn " + t.drawn + " / " + t.renderables)
        if state.mode == "second" {
            show_timings(t["gpu_ms"], t.script_ms, t.prep_ms + t.record_ms)
            return
        }
        state.seconds = state.seconds + 1
        state.frames = state.frames + t.fps
        for field in ["script_ms", "prep_ms", "record_ms"] { state.sums[field] = state.sums[field] + t[field] * t.fps }
        if t["gpu_ms"] != null {
            state.sums.gpu_ms = state.sums.gpu_ms + t.gpu_ms * t.fps
            state.gpu_frames = state.gpu_frames + t.fps
        }
        if state.seconds < 60 || state.frames <= 0.0 { return }
        let gpu = null
        if state.gpu_frames > 0.0 { gpu = state.sums.gpu_ms / state.gpu_frames }
        let n = state.frames
        show_timings(gpu, state.sums.script_ms / n, (state.sums.prep_ms + state.sums.record_ms) / n)
        clear_minute()
    }
    on(per_second, "Click", fn(event) {
        state.mode = "second"
        clear_minute()
        title_text.set_text("Performance")
    })
    on(per_minute, "Click", fn(event) {
        state.mode = "minute"
        clear_minute()
        title_text.set_text("Performance, 1 min")
        show_timings(null, null, null)
    })
    on(hide, "Click", fn(event) {
        state.snooze = SNOOZE_SECONDS
        clear_minute()
        body.set_rendered(false)
    })
    let clock = Animation.paused().length(BEATS_PER_SECOND) {
        name = "xr_frame_timings_clock"
        Keyframe.at(0.0) { tick() }
    }
    let root = T.position(position[0], position[1], position[2]).scale(0.0625, 0.0625, 0.0625) {
        name = "xr_fps_readout"
        Selectable.off()
        body
        clock
    }
    // The column's title bar drags the whole readout, so it is built once the
    // root exists, and hangs off the body so hiding hides it too.
    let title_bar = T {
        name = "xr_fps_readout_title_bar"
        Draggable.target(root).plane("object")
        Grabbable.off()
        Raycastable.enabled()
        Style {
            display("flex") align_items("center") width(COLUMN_WIDTH) height(TITLE_HEIGHT) padding_xy(0.35, 0.0)
            background_color([0.20, 0.30, 0.42, 0.9]) background_z(-0.01)
        }
        title_text
    }
    body.attach(T.position(0.0, COLUMN_TOP, 0.0) {
        name = "xr_fps_readout_column"
        LayoutRoot {
            available_width(COLUMN_WIDTH)
            title_bar
            row(components)
            row(drawn)
            row(gpu_line)
            row(script_line)
            row(render_line)
        }
    })
    // Looping: play() would run it once.
    clock.loop_anim()
    return root
}

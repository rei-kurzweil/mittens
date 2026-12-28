// Small XR frame-rate readout: the smoothed number with a static "fps" label,
// fixed beside the health bar, and above it a stats panel (kept out of the
// middle of the view) that drags on its own, top to bottom: a title bar
// (with the record button), then a line each, a small label
// and a larger value: components, renderables drawn / all, lights in the
// light buffer / all, skinned meshes drawn / all, joints posed a frame
// (hidden rigs are posed too), then where a frame's time goes in
// milliseconds per frame (Performance.get_timings_per_frame): GPU, scripts
// (MMS callbacks and keyframes) and render (prep plus recording, the CPU's
// share of drawing), and the three slowest systems this second (the
// update's phases, e.g. velocity_contacts, with their ms). Under the lines
// are its controls, clicked with a pointer:
//   - "1 s" / "1 min" (radio options): the last second's figures, refreshed
//     every second, or the last minute's average, refreshed every minute;
//   - "draws": a one-off draw census of the next frame (draw calls and
//     instances by phase, shape and material, owner) written to
//     benchmarks/draws-<unix time>.mms; the log names the file;
//   - "close": folds the panel away, leaving the fps number. Folded (as it
//     starts), it asks for nothing, so GPU timing stops too (it lapses 2.5 s
//     after the last ask) and no text is rebuilt, unless it is recording.
//     Click the fps number to open it again, or to fold it;
//   - record (the red square at the title bar's right, glowing while on):
//     click to start, again to stop. Every second's figures are kept and, on
//     stop, written by Performance.save_benchmark to
//     benchmarks/perf-<UTC time>.mms; the log names the file. Moments noted
//     with Performance.mark (tools/log_marker_pad.mms's buttons) go in their
//     second's `marks`: grep -n 'marks = "[^"]' finds them.
// A looping one-second clip drives it: no script runs between ticks.
// Anywhere on the panel but its buttons drags it about in the HUD's plane
// (pointer and trigger): down in front to read it, back up out of the way. The fps
// number stays put.
// RendererStats rebuilds only the fps number's glyphs; labels are built once.
// Mount it inside an existing hud() display so it adds no spring of its own.
// Position is in metres relative to that display. Beside the rooftop
// player's health bar (0.043 m tall), [0.24, 0.0215, 0.0] lines it up.
import { gaussian_glow_material, glow_point } from "./materials/glow_splat.mms"

let BEATS_PER_SECOND = 2.0
let SAVED_TITLE_SECONDS = 8
let RECORD_RED = [0.85, 0.08, 0.08, 1.0]
let WHITE = [1.0, 1.0, 1.0, 1.0]
let OPTION_BACK = [0.12, 0.13, 0.16, 0.85]
let BACKGROUND = [0.05, 0.06, 0.08, 0.45]
let FIELDS = ["gpu_ms", "script_ms", "prep_ms", "record_ms"]
// The panel is one layout, downward from its top: the title, rows of fixed
// height, then the controls; it starts just clear above the fps number.
// Layout places only children with a Style, and a Text sits at its box's
// top-left, so every text is in a styled cell of its own, sized by that
// cell's font_size, and rows centre the cells (align_items). Widths fit
// the text on one line (labels 14 columns at 0.3, values 13 at 0.45).
let COLUMN_WIDTH = 11.0
let PAD_X = 0.35
let LABEL_WIDTH = 4.3
let VALUE_WIDTH = COLUMN_WIDTH - 2.0 * PAD_X - LABEL_WIDTH
// The slowest systems' rows: the phase name (27 columns at 0.3), its ms.
let SYSTEM_MS_WIDTH = 2.2
let SYSTEM_NAME_WIDTH = COLUMN_WIDTH - 2.0 * PAD_X - SYSTEM_MS_WIDTH
let SYSTEM_ROWS = 3
let TITLE_HEIGHT = 0.9
let ROW_HEIGHT = 0.85
let ROWS = 8 + SYSTEM_ROWS
let CONTROLS_HEIGHT = 1.1
let LABEL_SIZE = 0.3
let VALUE_SIZE = 0.45
let TITLE_SIZE = 0.45
let CONTROL_SIZE = 0.45
let LABEL_COLOR = [0.72, 0.76, 0.82, 1.0]
let PANEL_HEIGHT = TITLE_HEIGHT + ROW_HEIGHT * ROWS + 0.2 + CONTROLS_HEIGHT
let PANEL_TOP = PANEL_HEIGHT + 0.4

fn tenths(value) {
    return "" + Math.floor(value * 10.0 + 0.5) / 10.0
}

fn ms_text(value) {
    if value == null { return "-- ms" }
    return tenths(value) + " ms"
}

// One line of the panel: a small label cell, then a larger value cell.
fn row(label, value) {
    return T {
        Raycastable.disabled()
        Style { display("flex") align_items("center") width(COLUMN_WIDTH) height(ROW_HEIGHT) padding_xy(PAD_X, 0.0) }
        T {
            Style { width(LABEL_WIDTH) font_size(LABEL_SIZE) color(LABEL_COLOR) }
            Text.sdf(true) { label }
        }
        T {
            Style { width(VALUE_WIDTH) font_size(VALUE_SIZE) color(WHITE) }
            value
        }
    }
}

// A slow system's line: its phase name (small, wide), then its ms.
fn system_row(name_text, ms_text) {
    return T {
        Raycastable.disabled()
        Style { display("flex") align_items("center") width(COLUMN_WIDTH) height(ROW_HEIGHT) padding_xy(PAD_X, 0.0) }
        T {
            Style { width(SYSTEM_NAME_WIDTH) font_size(LABEL_SIZE) color(LABEL_COLOR) }
            name_text
        }
        T {
            Style { width(SYSTEM_MS_WIDTH) font_size(VALUE_SIZE) color(WHITE) }
            ms_text
        }
    }
}

// A red square with a white dot, and a red halo over it shown while recording.
// At the title bar's right end, in front of it.
fn record_button(glow) {
    return T.position(COLUMN_WIDTH - 0.5, -TITLE_HEIGHT / 2.0, 0.03) {
        name = "xr_timings_record"
        Grabbable.off()
        Raycastable.click_only() { interaction_priority(150.0) }
        T.scale(0.65, 0.65, 1.0) {
            R.plane() { C.rgba(RECORD_RED[0], RECORD_RED[1], RECORD_RED[2], RECORD_RED[3]) EM.on() { intensity(1.0) } }
        }
        T.position(0.0, 0.0, 0.01).scale(0.32, 0.32, 1.0) {
            R.circle_2d() { C.rgba(1.0, 1.0, 1.0, 1.0) EM.on() { intensity(1.0) } }
        }
        glow
    }
}

// Sized and coloured by its cell's Style.
fn value_text(name, initial) {
    return Text.sdf(true) { name = name initial }
}

// A clickable row: a radio Option inside the Selection, or a plain button.
fn control(name, label, radio) {
    return T {
        name = name
        if radio { Option {} }
        Grabbable.off()
        Raycastable.click_only() { interaction_priority(150.0) }
        // Padding centres the text: an inline-block's contents don't align.
        Style {
            display("inline-block") padding_xy(0.3, (CONTROLS_HEIGHT - CONTROL_SIZE) / 2.0) margin_right(0.25)
            font_size(CONTROL_SIZE) color(WHITE)
            background_color(OPTION_BACK) background_z(-0.01)
        }
        T.position(0.0, 0.0, 0.02) {
            Raycastable.disabled()
            Text.sdf(true) { label }
        }
    }
}

export fn xr_fps_readout(position) {
    let components = value_text("xr_world_components", "--")
    let drawn = value_text("xr_world_drawn", "-- / --")
    let lights_line = value_text("xr_world_lights", "-- / --")
    let skinned_line = value_text("xr_world_skinned", "-- / --")
    let joints_line = value_text("xr_world_joints", "--")
    let gpu_line = value_text("xr_frame_gpu", "-- ms")
    let script_line = value_text("xr_frame_scripts", "-- ms")
    let render_line = value_text("xr_frame_render", "-- ms")
    let title_text = Text.sdf(true) { name = "xr_fps_readout_title_text" "Performance" }
    let system_names = []
    let system_ms = []
    for i in range(SYSTEM_ROWS) {
        system_names.push(value_text("xr_frame_system_" + i, "--"))
        system_ms.push(value_text("xr_frame_system_ms_" + i, "--"))
    }
    fn show_timings(gpu, scripts, render) {
        gpu_line.set_text(ms_text(gpu))
        script_line.set_text(ms_text(scripts))
        render_line.set_text(ms_text(render))
    }
    // mode: "second" or "minute". minute: weighted sums over the seconds so
    // far (each second's per-frame ms times its frames). open: the panel is
    // unfolded (it starts folded: just the fps number).
    // recording: snapshots so far, one a second; saved_title: seconds left
    // showing the saved file's name in the title.
    let state = { mode = "second" open = false seconds = 0 frames = 0.0 gpu_frames = 0.0 sums = { gpu_ms = 0.0 script_ms = 0.0 prep_ms = 0.0 record_ms = 0.0 }
        recording = false snapshots = [] saved_title = 0 }
    // Splats never occlude; it sits just in front of the square, out of raycasts.
    let record_glow = T.position(0.0, 0.0, 0.04) {
        name = "xr_timings_record_glow"
        Raycastable.disabled()
        gaussian_glow_material(1.6)
        glow_point(0.9, [1.0, 0.22, 0.16, 0.9])
    }
    let record = record_button(record_glow)
    fn base_title() {
        if state.mode == "minute" { return "Performance, 1 min" }
        return "Performance"
    }
    // The moments marked since the last call, as one string.
    fn new_marks() {
        let text = ""
        for mark in Performance.take_marks() {
            if text != "" { text = text + ", " }
            text = text + mark
        }
        return text
    }
    fn snapshot(t) {
        state.snapshots.push({
            marks = new_marks()
            second = len(state.snapshots) fps = t.fps frame_ms = t.frame_ms worst_frame_ms = t.worst_frame_ms
            gpu_ms = t["gpu_ms"] script_ms = t.script_ms systems_ms = t.systems_ms prep_ms = t.prep_ms record_ms = t.record_ms wait_ms = t.wait_ms
            components = t.components drawn = t.drawn renderables = t.renderables
            lights = t.lights drawn_lights = t.drawn_lights skinned = t.skinned drawn_skinned = t.drawn_skinned
            skins_updated = t.skins_updated joints_updated = t.joints_updated systems_top = t.systems_top views = t.views
            signals = t.signals signals_top = t.signals_top
            zone_sensors = t.zone_sensors zone_movers = t.zone_movers zone_pairs = t.zone_pairs zone_overlaps = t.zone_overlaps
            physics_steps = t.physics_steps step_bodies = t.step_bodies step_resting = t.step_resting step_moved = t.step_moved
            update_ms = t.update_ms xr_ms = t.xr_ms gpu_done_ms = t.gpu_done_ms end_frame_ms = t.end_frame_ms
            display_lead_ms = t["display_lead_ms"] overlapped = t.overlapped
            window_ms = t.window_ms between_ms = t.between_ms
            raycasts = t.raycasts tree_rebuilds = t.tree_rebuilds tree_patches = t.tree_patches tree_nodes = t.tree_nodes
            phases = t.phases profile = t.profile
        })
    }
    fn clear_minute() {
        state.seconds = 0
        state.frames = 0.0
        state.gpu_frames = 0.0
        for field in FIELDS { state.sums[field] = 0.0 }
    }
    let per_second = control("xr_timings_every_second", "1 s", true)
    let per_minute = control("xr_timings_every_minute", "1 min", true)
    let hide = control("xr_timings_hide", "close", false)
    // A one-off count of this frame's draw calls by phase, shape and
    // material, and owner (Performance.request_draw_census; the file is
    // logged).
    let census = control("xr_timings_draw_census", "draws", false)
    let body = T {
        name = "xr_fps_readout_body"
        // Only the title bar and controls take the pointer (their own
        // Raycastable).
        Raycastable.disabled()
        LayoutRoot {
            available_width(10.0)
            T {
                name = "xr_fps_number_box"
                // Click to open or fold the panel.
                Raycastable.click_only() { interaction_priority(150.0) }
                Style { display("inline-block") background_color([0.0, 0.0, 0.0, 0.2]) background_z(-0.01) }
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
    }
    fn tick() {
        let t = null
        if state.recording {
            t = Performance.get_timings_per_frame()
            snapshot(t)
            title_text.set_text(base_title() + "  rec " + len(state.snapshots) + " s")
        } else if state.saved_title > 0 {
            state.saved_title = state.saved_title - 1
            if state.saved_title == 0 { title_text.set_text(base_title()) }
        }
        if !state.open { return }
        if t == null { t = Performance.get_timings_per_frame() }
        components.set_text("" + t.components)
        drawn.set_text(t.drawn + " / " + t.renderables)
        lights_line.set_text(t.drawn_lights + " / " + t.lights)
        skinned_line.set_text(t.drawn_skinned + " / " + t.skinned)
        joints_line.set_text("" + Math.floor(t.joints_updated + 0.5))
        // The slowest systems this second (whichever mode).
        let systems = t["systems"]
        for i in range(SYSTEM_ROWS) {
            if systems && i < len(systems) {
                system_names[i].set_text(systems[i].name)
                system_ms[i].set_text(tenths(systems[i].ms))
            } else {
                system_names[i].set_text("--")
                system_ms[i].set_text("--")
            }
        }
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
        state.saved_title = 0
        title_text.set_text(base_title())
    })
    on(per_minute, "Click", fn(event) {
        state.mode = "minute"
        clear_minute()
        state.saved_title = 0
        title_text.set_text(base_title())
        show_timings(null, null, null)
    })
    on(record, "Click", fn(event) {
        if !state.recording {
            state.recording = true
            state.snapshots = []
            state.saved_title = 0
            // Marks from before the recording aren't part of it.
            new_marks()
            record_glow.set_rendered(true)
            title_text.set_text(base_title() + "  rec 0 s")
            return
        }
        state.recording = false
        record_glow.set_rendered(false)
        if len(state.snapshots) == 0 {
            title_text.set_text(base_title())
            return
        }
        // Marked since the last whole second: with that one.
        let late = new_marks()
        if late != "" {
            let last = state.snapshots[len(state.snapshots) - 1]
            if last.marks != "" { late = last.marks + ", " + late }
            last.marks = late
        }
        let path = Performance.save_benchmark(state.snapshots)
        print("[perf] saved " + len(state.snapshots) + " s of timings to " + path)
        state.snapshots = []
        state.saved_title = SAVED_TITLE_SECONDS
        // The path is in the log; the title keeps to one line.
        title_text.set_text("Saved, see log")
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
    // The stats panel, above the fps number; its title bar and its
    // background drag it (only it: the number stays beside the health bar). In the body, so hiding
    // hides it too.
    let panel = T.position(0.0, PANEL_TOP, 0.0) { name = "xr_fps_readout_panel" }
    body.attach(panel)
    let title_bar = T {
        name = "xr_fps_readout_title_bar"
        Draggable.target(panel).plane("object")
        Grabbable.off()
        Raycastable.enabled()
        Style {
            display("flex") align_items("center") width(COLUMN_WIDTH) height(TITLE_HEIGHT) padding_xy(PAD_X, 0.0)
            background_color([0.20, 0.30, 0.42, 0.9]) background_z(-0.01)
        }
        // An explicit width (a wrapped title is then measured and centred
        // right), leaving the bar's right end for the record button.
        T {
            Style { width(COLUMN_WIDTH - 2.0 * PAD_X - TITLE_HEIGHT) font_size(TITLE_SIZE) color(WHITE) }
            title_text
        }
    }
    // Behind the rows (which let rays through) and the buttons (which take
    // them first). There only while the panel is open: hidden, it would still
    // stop pointer rays.
    let backing = { root = null }
    fn show_background(on: bool) {
        if backing.root { backing.root.remove_subtree() }
        backing.root = null
        if !on { return }
        let background = T.position(COLUMN_WIDTH / 2.0, -PANEL_HEIGHT / 2.0, -0.03) {
            name = "xr_fps_readout_background"
            Draggable.target(panel).plane("object")
            Grabbable.off()
            Raycastable.enabled()
            T.scale(COLUMN_WIDTH, PANEL_HEIGHT, 1.0) {
                R.plane() { C.rgba(BACKGROUND[0], BACKGROUND[1], BACKGROUND[2], BACKGROUND[3]) }
            }
        }
        backing.root = background
        panel.attach(background)
    }
    let system_rows = []
    for i in range(SYSTEM_ROWS) {
        let one = system_row(system_names[i], system_ms[i])
        system_rows.push(one)
    }
    // Bound with let so they are built before attaching.
    let column = T {
        name = "xr_fps_readout_column"
        LayoutRoot {
            available_width(COLUMN_WIDTH)
            title_bar
            row("components", components)
            row("drawn / all", drawn)
            row("lights", lights_line)
            row("skinned", skinned_line)
            row("joints / frame", joints_line)
            row("gpu", gpu_line)
            row("scripts", script_line)
            row("render", render_line)
            for one in system_rows { one }
            // The Selection finds its Options among its descendants.
            T {
                name = "xr_timings_controls"
                Selection { name = "xr_timings_mode_selection" }
                Style { display("block") width(100%) margin_top(0.2) }
                per_second
                per_minute
                census
                hide
            }
        }
    }
    panel.attach(column)
    panel.attach(record)
    record_glow.set_rendered(false)
    // Folded to start; the fps number opens and folds it, "close" folds it.
    panel.set_rendered(false)
    fn set_open(open) {
        state.open = open
        clear_minute()
        show_background(open)
        panel.set_rendered(open)
    }
    on(hide, "Click", fn(event) { set_open(false) })
    on(census, "Click", fn(event) {
        Performance.request_draw_census()
        title_text.set_text("Draws saved, see log")
        state.saved_title = SAVED_TITLE_SECONDS
    })
    on(root.query("#xr_fps_number_box"), "Click", fn(event) { set_open(!state.open) })
    // Looping: play() would run it once.
    clock.loop_anim()
    return root
}

// Importable graphics settings panel; GraphicsSettingsSystem owns applied values.
import { info_panel, info_panel_body } from "../ui/info_panel.mms"

let QUALITY_STEPS = [64, 128, 256, 512, 1024, 1440, 2048]
// The LOD distance multiplier's choices: below 1 detail drops nearer
// (cheaper), above 1 farther away.
let LOD_SCALES = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0]
// Glow stack layer multiplier's choices (glow_stack.mms): below 1 fewer,
// brighter layers (less overdraw), above 1 more, fainter ones.
let GLOW_SCALES = [0.2, 0.4, 0.6, 1.0, 1.5, 2.0]
// Room depth: links added to every room graph's load distance (each graph
// keeps within its own min and max, so lowering it never leaves just the
// current room loaded unless the scene says so).
let ROOM_OFFSETS = [-2, -1, 0, 1, 2, 3]
let FOVEATION_LEVELS = ["off", "low", "medium", "high"]
let FOVEATION_LABELS = ["Off", "Low", "Medium", "High"]
let UNIT_SCALE = 0.08
let ROW_HEIGHT = 2.4
let TEXT_COLOR = [0.0, 0.0, 0.0, 1.0]
let BODY_COLOR = [0.98, 0.95, 0.84, 1.0]
let ROW_COLOR = [0.95, 0.91, 0.79, 1.0]
let ACCENT_COLOR = [0.57, 0.47, 0.31, 1.0]
let TRACK_WIDTH = 10.5 * UNIT_SCALE
let THUMB_RADIUS = 0.075
let SLIDER_WIDTH = TRACK_WIDTH - THUMB_RADIUS * 2.0 - 0.04

// The panel's copy of the applied settings (read_settings fills it).
type GraphicsPanelState = {
    bloom: bool, bloom_layers: f32, enabled: bool, reflections: bool,
    motion_enabled: bool, motion_paused: bool, quality?: f32, quality_index: f32,
    foveation: str, foveation_index: f32, lod_scale: f32, skinning_influences: f32,
    glow_scale: f32, room_offset: f32, detailed_destruction?: bool
}

type GraphicsSettingsPanelOptions = {
    root_name: str, title?: any, material?: any, mobile?: bool,
    foveation_only?: bool, refresh_rate?: bool
}

fn enabled_text(enabled: bool) -> str {
    if enabled { return "On" }
    return "Off"
}

fn lod_index(scale: f32) -> f32 {
    let found = 2
    for index in range(len(LOD_SCALES)) {
        if Math.abs(LOD_SCALES[index] - scale) < Math.abs(LOD_SCALES[found] - scale) { found = index }
    }
    return found
}

fn lod_text(scale: f32) -> str { return "x" + (Math.round(scale * 100.0) / 100.0) }

fn glow_index(scale: f32) -> f32 {
    let found = 3
    for index in range(len(GLOW_SCALES)) {
        if Math.abs(GLOW_SCALES[index] - scale) < Math.abs(GLOW_SCALES[found] - scale) { found = index }
    }
    return found
}

fn destruction_text(detailed: bool) -> str {
    if detailed { return "High" }
    return "Standard"
}

fn foveation_status_text() -> str {
    let status = GraphicsSettings.foveation.status()
    let applied = GraphicsSettings.foveation.applied_quality()
    if status == "accepted" { return "Applied: " + applied }
    if status == "pending" { return "Waiting to apply quality." }
    if status == "failed" {
        if applied != null { return "Request failed; last applied: " + applied }
        return "Foveation request failed."
    }
    return "XR foveation backend unavailable."
}

fn setting_toggle(enabled: bool, control_name: str) -> any {
    if enabled { return Toggle.on() { name = control_name } }
    return Toggle.off() { name = control_name }
}

fn read_settings(state: GraphicsPanelState) {
    state.foveation = GraphicsSettings.foveation.quality_level()
    state.foveation_index = 0
    for index in range(4) {
        if FOVEATION_LEVELS[index] == state.foveation { state.foveation_index = index }
    }
    state.bloom = GraphicsSettings.bloom.enabled()
    state.bloom_layers = GraphicsSettings.bloom.layer_count()
    state.enabled = GraphicsSettings.mirrors.enabled()
    state.reflections = GraphicsSettings.reflections.enabled()
    state.motion_enabled = GraphicsSettings.secondary_motion.enabled()
    state.motion_paused = GraphicsSettings.secondary_motion.paused()
    state.detailed_destruction = GraphicsSettings.destruction.detailed()
    state.lod_scale = GraphicsSettings.lod.distance_scale()
    state.skinning_influences = GraphicsSettings.skinning.influences()
    state.glow_scale = GraphicsSettings.glow.layer_scale()
    state.room_offset = GraphicsSettings.rooms.load_offset()
    state.quality = GraphicsSettings.mirrors.quality_override()
    state.quality_index = 3
    if state.quality != null {
        for index in range(7) {
            if Math.abs(QUALITY_STEPS[index] - state.quality) < Math.abs(QUALITY_STEPS[state.quality_index] - state.quality) {
                state.quality_index = index
            }
        }
    }
}

fn quality_text(state: GraphicsPanelState) -> str {
    if state.quality == null { return "Authored" }
    return "" + state.quality
}

fn toggle_control(toggle: any, label: str, control_name: str) -> any {
    return T {
        name = control_name
        Raycastable.click_only() { interaction_priority(120.0) }
        toggle
        Style {
            display("flex") width(5.0) height(2.1)
            align_items("center") justify_content("center") font_size(0.65)
            color(TEXT_COLOR) background_color([0.88, 0.81, 0.66, 1.0])
            background_z(0.01)
        }
        T.position(0.0, 0.0, 0.03) { Text.sdf(true) { label } }
    }
}

fn setting_label(text: str) -> any {
    return T {
        Style {
            display("flex") width(12.0) height(ROW_HEIGHT)
            align_items("center") padding_xy(0.35, 0.0) font_size(0.62)
        }
        T.position(0.0, 0.0, 0.03) { Text.sdf(true) { text } }
    }
}

fn section_heading(text: str, heading_name: str) -> any {
    return T {
        name = heading_name
        Style {
            display("flex") width(100%) height(2.0)
            align_items("center") padding_xy(0.35, 0.0)
            font_size(0.75) color(TEXT_COLOR)
        }
        T.position(0.0, 0.0, 0.03) { Text.sdf(true) { text } }
    }
}

fn setting_row(label: str, control: any, readout: any) -> any {
    return T {
        Style {
            display("flex") flex_direction("row") width(100%) height(ROW_HEIGHT)
            align_items("center") gap(0.35)
            background_color(ROW_COLOR) background_z(-0.02)
        }
        setting_label(label)
        T {
            // Controls own trigger drags even inside a grip-grabbable panel.
            Grabbable.off()
            Style {
                display("flex") width(10.5) height(ROW_HEIGHT) flex_grow(1.0)
                align_items("center") justify_content("center")
            }
            control
        }
        T {
            Style {
                display("flex") width(6.5) height(ROW_HEIGHT)
                align_items("center") justify_content("center") font_size(0.65)
            }
            T.position(0.0, 0.0, 0.03) { readout }
        }
    }
}

fn foveation_content(state: GraphicsPanelState) -> any {
    let foveation_track = T.scale(TRACK_WIDTH * 0.5, 0.025, 0.10) {
        R.cube() { C.rgba(0.73, 0.65, 0.50, 1.0) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let foveation_thumb = T.scale(THUMB_RADIUS, 0.14, 0.14) {
        R.sphere() { C.rgba(ACCENT_COLOR[0], ACCENT_COLOR[1], ACCENT_COLOR[2], ACCENT_COLOR[3]) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let foveation_slider = Slider.range(0, 3).step(1).value(state.foveation_index).width(SLIDER_WIDTH)
        .track(foveation_track).thumb(foveation_thumb) { name = "graphics_foveation_quality_slider" }
    let foveation_readout = Text.sdf(true) { name = "graphics_foveation_quality_readout" FOVEATION_LABELS[state.foveation_index] }
    on(foveation_slider, "SliderChanged", fn(event) {
        GraphicsSettings.foveation.quality(FOVEATION_LEVELS[event.value])
        read_settings(state)
        foveation_readout.set_text(FOVEATION_LABELS[state.foveation_index])
    })
    // No Toggle sidecar or click handler: unavailable eye tracking cannot be
    // activated by pointer, keyboard or synthetic ToggleChanged events.
    let foveation_eye_control = T {
        name = "graphics_foveation_eye_tracking_control"
        Raycastable.disabled()
        Style {
            display("flex") width(5.0) height(2.1) align_items("center") justify_content("center")
            font_size(0.65) color([0.45, 0.45, 0.43, 1]) background_color([0.82, 0.81, 0.77, 1])
        }
        T.position(0, 0, 0.03) { Text.sdf(true) { "Off" } }
    }
    return T {
        name = "graphics_foveation_content"
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) }
        section_heading("XR foveation", "graphics_foveation_heading")
        setting_row("Quality level", foveation_slider, foveation_readout)
        T {
            Style { color([0.45, 0.45, 0.43, 1]) }
            setting_row("Eye tracking", foveation_eye_control, Text.sdf(true) { "Coming soon" })
        }
        T {
            Style { width(100%) font_size(0.55) padding_xy(0.35, 0.15) }
            Text.sdf(true) { name = "graphics_foveation_status" foveation_status_text() }
        }
    }
}

fn refresh_selection(info: any) -> str {
    if info.override_hz == null { return "Scene default" }
    return "" + info.override_hz + " Hz"
}

fn refresh_status(info: any) -> str {
    if len(info.supported_hz) == 0 { return "Display refresh control unavailable." }
    let status = "Display rate pending"
    if info.current_hz != null { status = "Display " + info.current_hz + " Hz" }
    if info.rejected { return status + " (request rejected)" }
    if info.requested_hz != null && info.current_hz != null && Math.abs(info.requested_hz - info.current_hz) >= 0.01 {
        return status + " (requested " + info.requested_hz + " Hz)"
    }
    return status
}

fn xr_resolution_text() -> str {
    let info = GraphicsSettings.resolution.info()
    if info == null || info.active == null { return "Eye resolution pending" }
    return "Per eye " + info.active[0] + " x " + info.active[1] + " px"
}

fn refresh_rate_content() -> any {
    let info = GraphicsSettings.refresh_rate.info()
    let next = T {
        name = "graphics_refresh_rate_next"
        Raycastable.click_only() { interaction_priority(120.0) }
        Style {
            display("flex") width(5.0) height(2.1) align_items("center") justify_content("center")
            font_size(0.65) color(TEXT_COLOR) background_color([0.88, 0.81, 0.66, 1.0])
            background_z(0.01)
        }
        T.position(0, 0, 0.03) { Text.sdf(true) { "Next" } }
    }
    on(next, "Click", fn(event) {
        let current = GraphicsSettings.refresh_rate.info()
        let rates = current.supported_hz
        if len(rates) > 0 {
            let chosen = rates[0]
            for index in range(len(rates)) {
                if rates[index] == current.override_hz {
                    chosen = 0
                    if index + 1 < len(rates) { chosen = rates[index + 1] }
                }
            }
            GraphicsSettings.refresh_rate.set_hz(chosen)
        }
    })
    return T {
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) }
        section_heading("XR display", "graphics_refresh_rate_heading")
        setting_row("Refresh rate", next, Text.sdf(true) { name = "graphics_refresh_rate_readout" refresh_selection(info) })
        T {
            Style { width(100%) font_size(0.55) padding_xy(0.35, 0.15) }
            Text.sdf(true) { name = "graphics_refresh_rate_status" refresh_status(info) }
        }
        T {
            Style { width(100%) font_size(0.55) padding_xy(0.35, 0.15) }
            Text.sdf(true) { name = "graphics_xr_resolution" xr_resolution_text() }
        }
    }
}

fn skinning_content(state: GraphicsPanelState) -> any {
    let toggle = setting_toggle(state.skinning_influences == 2, "graphics_skinning_influences_toggle")
    let control = toggle_control(toggle, "Toggle", "graphics_skinning_influences_control")
    let readout = Text.sdf(true) { name = "graphics_skinning_influences_readout" "" + state.skinning_influences }
    on(toggle, "ToggleChanged", fn(event) {
        let count = 4
        if event.value { count = 2 }
        GraphicsSettings.skinning.set_influences(count)
        state.skinning_influences = GraphicsSettings.skinning.influences()
        readout.set_text("" + state.skinning_influences)
    })
    return T {
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) }
        section_heading("Skinning", "graphics_skinning_heading")
        setting_row("Bones per vertex", control, readout)
    }
}

fn glow_content(state: GraphicsPanelState) -> any {
    let track = T.scale(TRACK_WIDTH * 0.5, 0.025, 0.10) {
        R.cube() { C.rgba(0.73, 0.65, 0.50, 1.0) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let thumb = T.scale(THUMB_RADIUS, 0.14, 0.14) {
        R.sphere() { C.rgba(ACCENT_COLOR[0], ACCENT_COLOR[1], ACCENT_COLOR[2], ACCENT_COLOR[3]) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let slider = Slider.range(0.0, len(GLOW_SCALES) - 1.0).step(1.0).value(glow_index(state.glow_scale)).width(SLIDER_WIDTH)
        .track(track).thumb(thumb) { name = "graphics_glow_layers_slider" }
    let readout = Text.sdf(true) { name = "graphics_glow_layers_readout" lod_text(state.glow_scale) }
    on(slider, "SliderChanged", fn(event) {
        GraphicsSettings.glow.set_layer_scale(GLOW_SCALES[event.value])
        state.glow_scale = GraphicsSettings.glow.layer_scale()
        readout.set_text(lod_text(state.glow_scale))
    })
    return T {
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) }
        section_heading("Glow", "graphics_glow_heading")
        setting_row("Glow layers", slider, readout)
    }
}

fn room_offset_text(offset: f32) -> str {
    if offset > 0 { return "+" + offset }
    return "" + offset
}

fn room_content(state: GraphicsPanelState) -> any {
    let track = T.scale(TRACK_WIDTH * 0.5, 0.025, 0.10) {
        R.cube() { C.rgba(0.73, 0.65, 0.50, 1.0) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let thumb = T.scale(THUMB_RADIUS, 0.14, 0.14) {
        R.sphere() { C.rgba(ACCENT_COLOR[0], ACCENT_COLOR[1], ACCENT_COLOR[2], ACCENT_COLOR[3]) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let slider = Slider.range(0.0, len(ROOM_OFFSETS) - 1.0).step(1.0).value(state.room_offset - ROOM_OFFSETS[0]).width(SLIDER_WIDTH)
        .track(track).thumb(thumb) { name = "graphics_room_depth_slider" }
    let readout = Text.sdf(true) { name = "graphics_room_depth_readout" room_offset_text(state.room_offset) }
    on(slider, "SliderChanged", fn(event) {
        GraphicsSettings.rooms.set_load_offset(ROOM_OFFSETS[event.value])
        state.room_offset = GraphicsSettings.rooms.load_offset()
        readout.set_text(room_offset_text(state.room_offset))
    })
    return T {
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) }
        section_heading("Rooms", "graphics_rooms_heading")
        setting_row("Room depth", slider, readout)
    }
}

fn settings_content(state: GraphicsPanelState, options: GraphicsSettingsPanelOptions) -> any {
    read_settings(state)
    let foveation = foveation_content(state)
    if options["foveation_only"] == true {
        if options["refresh_rate"] != true { return foveation }
        return T {
            Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) }
            refresh_rate_content()
            foveation
        }
    }
    let skinning = skinning_content(state)
    let glow = glow_content(state)
    let rooms = room_content(state)
    if options["mobile"] == true {
        return T {
            Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) }
            refresh_rate_content()
            foveation
            skinning
            glow
            rooms
        }
    }
    let bloom_toggle = setting_toggle(state.bloom, "graphics_bloom_toggle")
    let bloom_control = toggle_control(bloom_toggle, "Toggle", "graphics_bloom_toggle_control")
    let bloom_readout = Text.sdf(true) { name = "graphics_bloom_readout" enabled_text(state.bloom) }
    let bloom_track = T.scale(TRACK_WIDTH * 0.5, 0.025, 0.10) {
        R.cube() { C.rgba(0.73, 0.65, 0.50, 1.0) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let bloom_thumb = T.scale(THUMB_RADIUS, 0.14, 0.14) {
        R.sphere() { C.rgba(ACCENT_COLOR[0], ACCENT_COLOR[1], ACCENT_COLOR[2], ACCENT_COLOR[3]) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let bloom_layers = Slider.range(1.0, 6.0).step(1.0).value(state.bloom_layers).width(SLIDER_WIDTH)
        .track(bloom_track).thumb(bloom_thumb) { name = "graphics_bloom_layers_slider" }
    let bloom_layers_readout = Text.sdf(true) { name = "graphics_bloom_layers_readout" "" + state.bloom_layers }
    on(bloom_toggle, "ToggleChanged", fn(event) {
        GraphicsSettings.bloom.toggle(event.value)
        state.bloom = GraphicsSettings.bloom.enabled()
        bloom_readout.set_text(enabled_text(state.bloom))
    })
    on(bloom_layers, "SliderChanged", fn(event) {
        GraphicsSettings.bloom.layers(event.value)
        state.bloom_layers = GraphicsSettings.bloom.layer_count()
        bloom_layers_readout.set_text("" + state.bloom_layers)
    })
    // Reflections: cube probes on, or each reflective surface's
    // view-independent stand-in (the pond shows its probe's sky flat).
    let reflections_toggle = setting_toggle(state.reflections, "graphics_reflections_toggle")
    let reflections_control = toggle_control(reflections_toggle, "Toggle", "graphics_reflections_toggle_control")
    let reflections_readout = Text.sdf(true) {
        name = "graphics_reflections_readout"
        enabled_text(state.reflections)
    }
    on(reflections_toggle, "ToggleChanged", fn(event) {
        GraphicsSettings.reflections.toggle(event.value)
        state.reflections = GraphicsSettings.reflections.enabled()
        reflections_readout.set_text(enabled_text(state.reflections))
    })
    let mirror_toggle = setting_toggle(state.enabled, "graphics_mirrors_toggle")
    let mirror_control = toggle_control(mirror_toggle, "Toggle", "graphics_mirrors_toggle_control")
    let toggle_readout = Text.sdf(true) {
        name = "graphics_mirrors_enabled_readout"
        enabled_text(state.enabled)
    }
    let track = T.scale(TRACK_WIDTH * 0.5, 0.025, 0.10) {
        R.cube() {
            C.rgba(0.73, 0.65, 0.50, 1.0)
            Raycastable.enabled() { interaction_priority(120.0) }
        }
    }
    let thumb = T.scale(THUMB_RADIUS, 0.14, 0.14) {
        R.sphere() {
            C.rgba(ACCENT_COLOR[0], ACCENT_COLOR[1], ACCENT_COLOR[2], ACCENT_COLOR[3])
            Raycastable.enabled() { interaction_priority(120.0) }
        }
    }
    let quality_slider = Slider.range(0.0, 6.0).step(1.0).value(state.quality_index).width(SLIDER_WIDTH)
        .track(track).thumb(thumb) { name = "graphics_mirrors_quality_slider" }
    let quality_readout = Text.sdf(true) {
        name = "graphics_mirrors_quality_readout"
        quality_text(state)
    }
    let motion_toggle = setting_toggle(state.motion_enabled, "graphics_secondary_motion_toggle")
    let motion_control = toggle_control(motion_toggle, "Toggle", "graphics_secondary_motion_toggle_control")
    let motion_readout = Text.sdf(true) {
        name = "graphics_secondary_motion_readout"
        enabled_text(state.motion_enabled)
    }
    let pause_toggle = setting_toggle(state.motion_paused, "graphics_secondary_motion_pause_toggle")
    let pause_control = toggle_control(pause_toggle, "Pause", "graphics_secondary_motion_pause_control")
    let pause_readout = Text.sdf(true) {
        name = "graphics_secondary_motion_pause_readout"
        enabled_text(state.motion_paused)
    }

    on(mirror_toggle, "ToggleChanged", fn(event) {
        GraphicsSettings.mirrors.toggle(event.value)
        state.enabled = GraphicsSettings.mirrors.enabled()
        toggle_readout.set_text(enabled_text(state.enabled))
    })
    on(quality_slider, "SliderChanged", fn(event) {
        GraphicsSettings.mirrors.quality(QUALITY_STEPS[event.value])
        read_settings(state)
        quality_readout.set_text(quality_text(state))
    })
    on(motion_toggle, "ToggleChanged", fn(event) {
        GraphicsSettings.secondary_motion.toggle(event.value)
        state.motion_enabled = GraphicsSettings.secondary_motion.enabled()
        motion_readout.set_text(enabled_text(state.motion_enabled))
    })
    on(pause_toggle, "ToggleChanged", fn(event) {
        GraphicsSettings.secondary_motion.pause(event.value)
        state.motion_paused = GraphicsSettings.secondary_motion.paused()
        pause_readout.set_text(enabled_text(state.motion_paused))
    })

    let destruction_toggle = setting_toggle(state.detailed_destruction, "graphics_destruction_detail_toggle")
    let destruction_control = toggle_control(destruction_toggle, "Toggle", "graphics_destruction_detail_control")
    let destruction_readout = Text.sdf(true) { name = "graphics_destruction_detail_readout" destruction_text(state.detailed_destruction) }
    on(destruction_toggle, "ToggleChanged", fn(event) {
        GraphicsSettings.destruction.set_detailed(event.value)
        state.detailed_destruction = GraphicsSettings.destruction.detailed()
        destruction_readout.set_text(destruction_text(state.detailed_destruction))
    })
    let lod_track = T.scale(TRACK_WIDTH * 0.5, 0.025, 0.10) {
        R.cube() { C.rgba(0.73, 0.65, 0.50, 1.0) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let lod_thumb = T.scale(THUMB_RADIUS, 0.14, 0.14) {
        R.sphere() { C.rgba(ACCENT_COLOR[0], ACCENT_COLOR[1], ACCENT_COLOR[2], ACCENT_COLOR[3]) Raycastable.enabled() { interaction_priority(120.0) } }
    }
    let lod_slider = Slider.range(0.0, 6.0).step(1.0).value(lod_index(state.lod_scale)).width(SLIDER_WIDTH)
        .track(lod_track).thumb(lod_thumb) { name = "graphics_lod_distance_slider" }
    let lod_readout = Text.sdf(true) { name = "graphics_lod_distance_readout" lod_text(state.lod_scale) }
    on(lod_slider, "SliderChanged", fn(event) {
        GraphicsSettings.lod.set_distance_scale(LOD_SCALES[event.value])
        state.lod_scale = GraphicsSettings.lod.distance_scale()
        lod_readout.set_text(lod_text(state.lod_scale))
    })
    return T {
        name = "graphics_settings_content"
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) }
        foveation
        skinning
        glow
        section_heading("Bloom", "graphics_bloom_heading")
        setting_row("Toggle bloom", bloom_control, bloom_readout)
        setting_row("Pyramid levels", bloom_layers, bloom_layers_readout)
        section_heading("Reflections", "graphics_reflections_heading")
        setting_row("Toggle reflections", reflections_control, reflections_readout)
        section_heading("Mirrors", "graphics_mirrors_heading")
        setting_row("Toggle mirrors", mirror_control, toggle_readout)
        setting_row("Mirror resolution", quality_slider, quality_readout)
        section_heading("Secondary motion", "graphics_secondary_motion_heading")
        setting_row("Toggle secondary motion", motion_control, motion_readout)
        setting_row("Pause (keep pose)", pause_control, pause_readout)
        section_heading("Destruction", "graphics_destruction_heading")
        setting_row("Debris detail", destruction_control, destruction_readout)
        section_heading("Level of detail", "graphics_lod_heading")
        setting_row("Detail distance", lod_slider, lod_readout)
        rooms
    }
}

// Required: root_name. Optional: title (string or complete title-bar component).
// Optional: mobile shows refresh rate, foveation, skinning and glow.
// foveation_only shows just foveation unless refresh_rate is also enabled.
// Material supplies a custom surface.
// The caller owns world placement; custom title bars own layout/movement markers.
export fn graphics_settings_panel(options: GraphicsSettingsPanelOptions) -> any {
    let title = "Graphics settings"
    if options["title"] != null { title = options.title }
    let state = { bloom = true bloom_layers = 1 enabled = true reflections = true motion_enabled = true motion_paused = false quality = null quality_index = 3 foveation = "off" foveation_index = 0 lod_scale = 1.0 skinning_influences = 4 glow_scale = 1.0 room_offset = 0 }
    let panel = info_panel({
        sdf = true
        root_name = options.root_name
        material = options["material"]
        width_gu = 32.0
        unit_scale = UNIT_SCALE
        title = title
        title_background_color = [0.93, 0.87, 0.71, 1.0]
        title_text_color = TEXT_COLOR
        toggle_background_color = [0.88, 0.81, 0.66, 1.0]
        toggle_icon_color = TEXT_COLOR
        toggle_icon_glow_intensity = 0.0
        body_background_color = BODY_COLOR
        body_text_color = TEXT_COLOR
        content = settings_content(state, options)
    })
    // Grip grabbing reparents the inner panel root away from its layout slot.
    // Keep selection exclusion and restore delivery on that moving root.
    let panel_root = panel.query("#" + options.root_name)
    let selection_guard = Selectable.off()
    panel_root.attach(selection_guard)
    let body_mount = panel.query("#accordion_body_mount")
    on(panel_root, "DataEvent", fn(event) {
        if event == "AccordionRestoreRequested" {
            body_mount.attach(info_panel_body({
                content = settings_content(state, options)
                body_background_color = BODY_COLOR
                body_text_color = TEXT_COLOR
            }))
        }
    })
    // The subscription captures the stable panel name, then resolves current
    // controls so minimized/deleted bodies never leave stale control handles.
    on_global("DataEvent", fn(event) {
        if event == "GraphicsSettingsChanged" {
            read_settings(state)
            let current_panel = query("#" + options.root_name)
            if current_panel {
                let refresh_readout = current_panel.query("#graphics_refresh_rate_readout")
                if refresh_readout {
                    let info = GraphicsSettings.refresh_rate.info()
                    refresh_readout.set_text(refresh_selection(info))
                    current_panel.query("#graphics_refresh_rate_status").set_text(refresh_status(info))
                    current_panel.query("#graphics_xr_resolution").set_text(xr_resolution_text())
                }
                let foveation_slider = current_panel.query("#graphics_foveation_quality_slider")
                let foveation_readout = current_panel.query("#graphics_foveation_quality_readout")
                if foveation_slider { foveation_slider.sync_value(state.foveation_index) }
                if foveation_readout { foveation_readout.set_text(FOVEATION_LABELS[state.foveation_index]) }
                let foveation_status = current_panel.query("#graphics_foveation_status")
                if foveation_status { foveation_status.set_text(foveation_status_text()) }
                let bloom_toggle = current_panel.query("#graphics_bloom_toggle")
                let bloom_readout = current_panel.query("#graphics_bloom_readout")
                let bloom_layers = current_panel.query("#graphics_bloom_layers_slider")
                let bloom_layers_readout = current_panel.query("#graphics_bloom_layers_readout")
                if bloom_toggle { bloom_toggle.sync_value(state.bloom) }
                if bloom_readout { bloom_readout.set_text(enabled_text(state.bloom)) }
                if bloom_layers { bloom_layers.sync_value(state.bloom_layers) }
                if bloom_layers_readout { bloom_layers_readout.set_text("" + state.bloom_layers) }
                let reflections_toggle = current_panel.query("#graphics_reflections_toggle")
                let reflections_readout = current_panel.query("#graphics_reflections_readout")
                if reflections_toggle { reflections_toggle.sync_value(state.reflections) }
                if reflections_readout { reflections_readout.set_text(enabled_text(state.reflections)) }
                let toggle = current_panel.query("#graphics_mirrors_toggle")
                let readout = current_panel.query("#graphics_mirrors_enabled_readout")
                if toggle { toggle.sync_value(state.enabled) }
                if readout { readout.set_text(enabled_text(state.enabled)) }
                let slider = current_panel.query("#graphics_mirrors_quality_slider")
                let quality_readout = current_panel.query("#graphics_mirrors_quality_readout")
                if slider { slider.sync_value(state.quality_index) }
                if quality_readout { quality_readout.set_text(quality_text(state)) }
                let motion_toggle = current_panel.query("#graphics_secondary_motion_toggle")
                let motion_readout = current_panel.query("#graphics_secondary_motion_readout")
                if motion_toggle { motion_toggle.sync_value(state.motion_enabled) }
                if motion_readout { motion_readout.set_text(enabled_text(state.motion_enabled)) }
                let pause_toggle = current_panel.query("#graphics_secondary_motion_pause_toggle")
                let pause_readout = current_panel.query("#graphics_secondary_motion_pause_readout")
                if pause_toggle { pause_toggle.sync_value(state.motion_paused) }
                if pause_readout { pause_readout.set_text(enabled_text(state.motion_paused)) }
                let destruction_toggle = current_panel.query("#graphics_destruction_detail_toggle")
                let destruction_readout = current_panel.query("#graphics_destruction_detail_readout")
                if destruction_toggle { destruction_toggle.sync_value(state.detailed_destruction) }
                if destruction_readout { destruction_readout.set_text(destruction_text(state.detailed_destruction)) }
                let lod_slider = current_panel.query("#graphics_lod_distance_slider")
                let lod_readout = current_panel.query("#graphics_lod_distance_readout")
                if lod_slider { lod_slider.sync_value(lod_index(state.lod_scale)) }
                if lod_readout { lod_readout.set_text(lod_text(state.lod_scale)) }
                let skinning_toggle = current_panel.query("#graphics_skinning_influences_toggle")
                let skinning_readout = current_panel.query("#graphics_skinning_influences_readout")
                if skinning_toggle { skinning_toggle.sync_value(state.skinning_influences == 2) }
                if skinning_readout { skinning_readout.set_text("" + state.skinning_influences) }
                let glow_slider = current_panel.query("#graphics_glow_layers_slider")
                let glow_readout = current_panel.query("#graphics_glow_layers_readout")
                if glow_slider { glow_slider.sync_value(glow_index(state.glow_scale)) }
                if glow_readout { glow_readout.set_text(lod_text(state.glow_scale)) }
                let room_slider = current_panel.query("#graphics_room_depth_slider")
                let room_readout = current_panel.query("#graphics_room_depth_readout")
                if room_slider { room_slider.sync_value(state.room_offset - ROOM_OFFSETS[0]) }
                if room_readout { room_readout.set_text(room_offset_text(state.room_offset)) }
            }
        }
    })
    return panel
}

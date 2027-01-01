// Importable panel for the current session's input defaults.
import { info_panel } from "../ui/info_panel.mms"

let STICK_MODES = [
    { id = "orbit" label = "Orbit in third person" },
    { id = "turn" label = "Turn player" },
    { id = "strafe" label = "Off" },
]
// The key that gives mouse look to a hand while held (left key: right hand,
// right key: left hand). Physical keys, as printed on the keyboard.
let HAND_MODIFIERS = [
    { id = "ctrl" label = "Ctrl" },
    { id = "alt" label = "Alt" },
]

// On an avatar with expressions, what opens the expression wheel: the right
// stick (instead of its own job above), the right stick while the right grip
// is held, or nothing.
let EXPRESSION_STICK = [
    { id = "stick" label = "Right stick" },
    { id = "grip" label = "Grip + stick" },
    { id = "off" label = "Off" },
]
// The voice chat button (X on the left controller; M on the keyboard): press
// to mute or unmute (voice activation otherwise), or hold to talk.
let VOICE_BUTTON = [
    { id = "mute" label = "Mute toggle" },
    { id = "push_to_talk" label = "Push to talk" },
]

// The right-hand button that gets in and out of seats (XR).
let SEAT_BUTTON = [
    { id = "b" label = "B" },
    { id = "a" label = "A" },
]

fn radio_text(mode, selected) {
    if mode.id == selected { return "(o) " + mode.label }
    return "( ) " + mode.label
}

fn stick_mode_button(mode) {
    let button = T {
        name = "input_stick_mode_" + mode.id
        Grabbable.off()
        Raycastable.click_only() { interaction_priority(120.0) }
        Style {
            display("flex") width(9.0) height(2.4)
            align_items("center") padding_xy(0.5, 0.0) font_size(0.62)
            background_color([0.88, 0.81, 0.66, 1.0]) background_z(0.01)
        }
        T.position(0.0, 0.0, 0.03) {
            Raycastable.disabled()
            Text.sdf(true) { name = "input_stick_mode_" + mode.id + "_label" radio_text(mode, InputSettings.xr.stick_mode()) }
        }
    }
    on(button, "Click", fn(event) { InputSettings.xr.set_stick_mode(mode.id) })
    return button
}

// Picking things up: hold the grip to keep holding, or press once to pick up
// and again to let go. Tools (guns, the gohei) and other objects separately.
let GRAB_KINDS = [
    { id = "tools" label = "Tools" },
    { id = "objects" label = "Objects" },
]
let GRAB_MODES = [
    { id = "hold" label = "Hold" },
    { id = "toggle" label = "Toggle" },
]

fn grab_mode_button(kind, mode) {
    let id = "input_grab_" + kind.id + "_" + mode.id
    let button = T {
        name = id
        Grabbable.off()
        Raycastable.click_only() { interaction_priority(120.0) }
        Style {
            display("flex") width(7.0) height(2.4)
            align_items("center") padding_xy(0.5, 0.0) font_size(0.62)
            background_color([0.88, 0.81, 0.66, 1.0]) background_z(0.01)
        }
        T.position(0.0, 0.0, 0.03) {
            Raycastable.disabled()
            Text.sdf(true) { name = id + "_label" radio_text(mode, InputSettings.grab.mode(kind.id)) }
        }
    }
    on(button, "Click", fn(event) { InputSettings.grab.set_mode(kind.id, mode.id) })
    return button
}

fn grab_mode_row(kind) {
    return T {
        Style {
            display("flex") flex_direction("row") width(100%) height(3.2)
            align_items("center") gap(0.35)
            background_color([0.95, 0.91, 0.79, 1.0]) background_z(-0.02)
        }
        T {
            Style {
                display("flex") width(8.0) height(3.2)
                align_items("center") padding_xy(0.35, 0.0) font_size(0.62)
            }
            T.position(0.0, 0.0, 0.03) { Text.sdf(true) { kind.label } }
        }
        for mode in GRAB_MODES { grab_mode_button(kind, mode) }
    }
}

fn hand_modifier_button(modifier) {
    let button = T {
        name = "input_hand_modifier_" + modifier.id
        Grabbable.off()
        Raycastable.click_only() { interaction_priority(120.0) }
        Style {
            display("flex") width(6.0) height(2.4)
            align_items("center") padding_xy(0.5, 0.0) font_size(0.62)
            background_color([0.88, 0.81, 0.66, 1.0]) background_z(0.01)
        }
        T.position(0.0, 0.0, 0.03) {
            Raycastable.disabled()
            Text.sdf(true) { name = "input_hand_modifier_" + modifier.id + "_label" radio_text(modifier, InputSettings.keyboard.hand_modifier()) }
        }
    }
    on(button, "Click", fn(event) { InputSettings.keyboard.set_hand_modifier(modifier.id) })
    return button
}

// A labelled row of radio buttons, named "<prefix>_<choice id>", for a
// setting read with get() and changed with set(id).
fn choice_row(prefix, label, choices, get, set, button_width) {
    fn choice_button(choice) {
        let button = T {
            name = prefix + "_" + choice.id
            Grabbable.off()
            Raycastable.click_only() { interaction_priority(120.0) }
            Style {
                display("flex") width(button_width) height(2.4)
                align_items("center") padding_xy(0.5, 0.0) font_size(0.62)
                background_color([0.88, 0.81, 0.66, 1.0]) background_z(0.01)
            }
            T.position(0.0, 0.0, 0.03) {
                Raycastable.disabled()
                Text.sdf(true) { name = prefix + "_" + choice.id + "_label" radio_text(choice, get()) }
            }
        }
        on(button, "Click", fn(event) { set(choice.id) })
        return button
    }
    return T {
        Style {
            display("flex") flex_direction("row") width(100%) height(3.2)
            align_items("center") gap(0.35)
            background_color([0.95, 0.91, 0.79, 1.0]) background_z(-0.02)
        }
        T {
            Style {
                display("flex") width(8.0) height(3.2)
                align_items("center") padding_xy(0.35, 0.0) font_size(0.62)
            }
            T.position(0.0, 0.0, 0.03) { Text.sdf(true) { label } }
        }
        for choice in choices { choice_button(choice) }
    }
}

fn sync_choice_row(panel, prefix, choices, selected) {
    for choice in choices {
        let label = panel.query("#" + prefix + "_" + choice.id + "_label")
        if label { label.set_text(radio_text(choice, selected)) }
    }
}

export fn sync_input_settings(panel) {
    let selected = InputSettings.xr.stick_mode()
    for mode in STICK_MODES {
        let label = panel.query("#input_stick_mode_" + mode.id + "_label")
        if label { label.set_text(radio_text(mode, selected)) }
    }
    let modifier = InputSettings.keyboard.hand_modifier()
    for choice in HAND_MODIFIERS {
        let label = panel.query("#input_hand_modifier_" + choice.id + "_label")
        if label { label.set_text(radio_text(choice, modifier)) }
    }
    sync_choice_row(panel, "input_expression_stick", EXPRESSION_STICK, InputSettings.xr.expression_stick())
    sync_choice_row(panel, "input_seat_button", SEAT_BUTTON, InputSettings.xr.seat_button())
    sync_choice_row(panel, "input_voice_button", VOICE_BUTTON, InputSettings.voice.button())
    for kind in GRAB_KINDS {
        let selected_mode = InputSettings.grab.mode(kind.id)
        for mode in GRAB_MODES {
            let label = panel.query("#input_grab_" + kind.id + "_" + mode.id + "_label")
            if label { label.set_text(radio_text(mode, selected_mode)) }
        }
    }
}

fn input_settings_content() {
    return T {
        name = "input_settings_content"
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.5) }
        T {
            Style { display("block") width(100%) font_size(0.70) }
            Text.sdf(true) { "XR controls" }
        }
        T {
            Style {
                display("flex") flex_direction("row") width(100%) height(3.2)
                align_items("center") gap(0.35)
                background_color([0.95, 0.91, 0.79, 1.0]) background_z(-0.02)
            }
            T {
                Style {
                    display("flex") width(8.0) height(3.2)
                    align_items("center") padding_xy(0.35, 0.0) font_size(0.62)
                }
                T.position(0.0, 0.0, 0.03) { Text.sdf(true) { "Right stick" } }
            }
            for mode in STICK_MODES { stick_mode_button(mode) }
        }
        T {
            Style { display("block") width(100%) font_size(0.55) }
            Text.sdf(true) { "The left stick moves and strafes." }
        }
        choice_row("input_expression_stick", "Expressions", EXPRESSION_STICK,
            fn() { return InputSettings.xr.expression_stick() },
            fn(id) { InputSettings.xr.set_expression_stick(id) }, 9.0)
        T {
            Style { display("block") width(100%) font_size(0.55) }
            Text.sdf(true) { "On avatars with expressions. Grip + stick: the stick does the above until you hold the right grip." }
        }
        choice_row("input_seat_button", "Seats", SEAT_BUTTON,
            fn() { return InputSettings.xr.seat_button() },
            fn(id) { InputSettings.xr.set_seat_button(id) }, 9.0)
        T {
            Style { display("block") width(100%) font_size(0.55) }
            Text.sdf(true) { "Gets in and out of the seat you look at. B still jumps when there's no seat." }
        }
        T {
            Style { display("block") width(100%) font_size(0.70) }
            Text.sdf(true) { "Voice chat" }
        }
        choice_row("input_voice_button", "X button", VOICE_BUTTON,
            fn() { return InputSettings.voice.button() },
            fn(id) { InputSettings.voice.set_button(id) }, 9.0)
        T {
            Style { display("block") width(100%) font_size(0.55) }
            Text.sdf(true) { "Mute toggle: your voice goes out while you speak; press X (M on the keyboard) to mute. Push to talk: hold it." }
        }
        T {
            Style { display("block") width(100%) font_size(0.70) }
            Text.sdf(true) { "Keyboard and mouse" }
        }
        T {
            Style {
                display("flex") flex_direction("row") width(100%) height(3.2)
                align_items("center") gap(0.35)
                background_color([0.95, 0.91, 0.79, 1.0]) background_z(-0.02)
            }
            T {
                Style {
                    display("flex") width(8.0) height(3.2)
                    align_items("center") padding_xy(0.35, 0.0) font_size(0.62)
                }
                T.position(0.0, 0.0, 0.03) { Text.sdf(true) { "Hand key" } }
            }
            for modifier in HAND_MODIFIERS { hand_modifier_button(modifier) }
        }
        T {
            Style { display("block") width(100%) font_size(0.55) }
            Text.sdf(true) { "Hold it to move a hand with the mouse: left key, right hand." }
        }
        T {
            Style { display("block") width(100%) font_size(0.70) }
            Text.sdf(true) { "Picking up" }
        }
        for kind in GRAB_KINDS { grab_mode_row(kind) }
        T {
            Style { display("block") width(100%) font_size(0.55) }
            Text.sdf(true) { "Hold: keep the grip held. Toggle: press to pick up, again to let go." }
        }
    }
}

// Required: root_name. The caller owns world placement.
export fn input_settings_panel(options) {
    let panel = info_panel({
        sdf = true
        root_name = options.root_name
        width_gu = 40.0
        unit_scale = 0.08
        title = "Input settings"
        toggle_icon_glow_intensity = 0.0
        content_factory = fn() { return input_settings_content() }
    })
    let root = panel.query("#" + options.root_name)
    let selection_guard = Selectable.off()
    root.attach(selection_guard)
    on_global("DataEvent", fn(event) {
        if event != "InputSettingsChanged" { return }
        let current_panel = query("#" + options.root_name)
        if current_panel { sync_input_settings(current_panel) }
    })
    return panel
}

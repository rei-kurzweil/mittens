// Run with your OpenXR runtime active:
// cargo run --release -- load examples/mitten-emote-mirror.mms
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { vroid_facial_emote_mixer, vroid_facial_emotes } from "../assets/components/animations/facial_emotes.mms"
import { settings_slider } from "../assets/components/panels/xr_settings_panel.mms"
import { emote_wheel } from "../assets/components/ui/emote_wheel.mms"

XR.on()
BGC.rgba(0.20, 0.23, 0.28, 1.0)
AL.rgb(0.48, 0.49, 0.53)
T.position(-2.0, 4.0, -2.5) { DL { intensity(0.8) } }

T.position(0.0, -0.10, -1.0).scale(8.0, 0.20, 8.0) {
    R.cube() { C.rgba(0.25, 0.29, 0.35, 1.0) }
    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() {} }
}

T.position(0.0, 1.14, -1.65) {
    name = "emote_preview_mirror"
    T.position(0.0, 0.0, -0.02).scale(1.48, 2.29, 0.025) {
        R.cube() { C.rgba(0.13, 0.16, 0.22, 1.0) }
    }
    T.scale(1.40, 2.21, 1.0) {
        R.plane() { Mirror.quality(1440) {} }
    }
}

let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {
    name = "emote_preview_voice_level"
}
let voice_amount = 0.65
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten"
    use_xr = true use_desktop = false camera_far = 30.0 emote_wheel = false
    voice_level = voice_level
    mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = voice_amount }
})
local.locomotion
// Reserve the other stick for this demo even if the user's preference is Turn.
local.gamepad.set_stick_mode("strafe")

let mix = vroid_facial_emote_mixer(local.model, local.avatar(), voice_amount)
let presets = vroid_facial_emotes()
let wheel = emote_wheel(presets, mix.play, null)
T.position(1.05, 1.60, -1.58).scale(0.82, 0.82, 0.82) { wheel.root }
wheel.root.set_rendered(false)

T.position(0.78, 1.23, -1.58).scale(0.024, 0.024, 1.0) {
    Unlit {}
    Text.sdf(true) {
        "Right stick to aim\nA to play, B to clear"
        C.rgba(0.91, 0.93, 1.0, 1.0)
    }
}

let slider = settings_slider("emote_voice_mix", 0.0, 1.0, 0.01, 0.5, 6.5)
let mix_label = Text.sdf(true) { "Emote 50% / Voice 50%" C.rgba(0.91, 0.93, 1.0, 1.0) }
T.position(1.03, 0.99, -1.58) { slider }
T.position(0.79, 1.07, -1.58).scale(0.022, 0.022, 1.0) { Unlit {} mix_label }
on(slider, "SliderChanged", fn(event) {
    mix.set_voice_share(event.value)
    let voice = Math.round(event.value * 100.0)
    mix_label.set_text("Emote " + (100 - voice) + "% / Voice " + voice + "%")
})

let state = { open = false armed = true }
on(local.gamepad, "XrAxisChanged", fn(event) {
    if event.control != "RightStick" { return }
    let x = event.value[0]
    let y = event.value[1]
    let distance_squared = x * x + y * y
    if distance_squared < 0.24 * 0.24 { state.armed = true }
    if !state.open && state.armed && distance_squared >= 0.35 * 0.35 {
        state.armed = false
        state.open = true
        wheel.root.set_rendered(true)
    }
    if state.open { wheel.aim(event.value) }
})

on(local.gamepad, "XrButtonDown", fn(event) {
    if event.control == "ButtonA" && state.open {
        wheel.confirm()
    } else if event.control == "ButtonB" {
        mix.play(null)
        state.open = false
        wheel.aim([0.0, 0.0])
        wheel.root.set_rendered(false)
    }
})

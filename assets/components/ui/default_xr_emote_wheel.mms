import { emote_wheel } from "./emote_wheel.mms"
import { settings_slider } from "../panels/xr_settings_panel.mms"
import { facial_emote_player, vroid_facial_emote_mixer, vroid_facial_emotes } from "../animations/facial_emotes.mms"

// Each emote played or cleared is also announced as a DataEvent on the
// model, "XrEmote_<preset id>" or "XrEmote_none", for whoever shares it
// (peer_players sends it to the other player).
export fn mount_xr_emote_wheel(anchor, model, avatar, voice_amount) {
    let player = facial_emote_player(model)
    let mix = null
    if voice_amount != null {
        mix = vroid_facial_emote_mixer(model, avatar, voice_amount)
        player = mix.play
    }
    fn play(preset) {
        player(preset)
        let id = "none"
        if preset != null { id = preset.id }
        emit_data(model, "XrEmote_" + id)
    }
    let state = { active_id = null slider_open = false voice_share = 0.5 }
    let slider_mount = T {}
    anchor.attach(slider_mount)
    fn caption() {
        let voice = Math.round(state.voice_share * 100.0)
        return "Emote " + (100 - voice) + "% / Voice " + voice + "%"
    }
    fn show_slider() {
        if mix == null || state.slider_open { return }
        let slider = settings_slider("xr_emote_voice_mix", 0.0, 1.0, 0.01, state.voice_share, 6.5)
        let label = Text.sdf(true) { caption() C.rgba(0.91, 0.93, 1.0, 1.0) }
        on(slider, "SliderChanged", fn(event) {
            state.voice_share = event.value
            mix.set_voice_share(state.voice_share)
            label.set_text(caption())
        })
        let panel = T {
            T.position(0.0, -0.44, 0.0) { slider }
            T.position(-0.24, -0.39, 0.0).scale(0.022, 0.022, 1.0) { Unlit {} label }
        }
        slider_mount.attach(panel)
        state.slider_open = true
    }
    let presets = vroid_facial_emotes()
    let wheel = emote_wheel(presets, fn(preset) {
        if state.active_id == preset.id {
            play(null)
            state.active_id = null
        } else {
            play(preset)
            state.active_id = preset.id
        }
    }, null)
    anchor.attach(wheel.root)
    wheel.root.set_rendered(false)

    on(anchor, "XrAxisChanged", fn(event) {
        wheel.root.set_rendered(true)
        wheel.aim(event.value)
        show_slider()
    })
    on(anchor, "DataEvent", fn(event) {
        if event == "Clear" {
            play(null)
            return
        }
        if event == "Commit" { wheel.confirm() }
        wheel.aim([0.0, 0.0])
        wheel.root.set_rendered(false)
        if state.slider_open {
            slider_mount.remove_child(0)
            state.slider_open = false
        }
    })
}

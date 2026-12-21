// The voice chat button for a scene's VoiceChat, as the Input settings'
// voice row chooses (InputSettings.voice.button()):
//   "mute"          voice activation; a press of X (left controller) or M
//                   (keyboard) mutes or unmutes
//   "push_to_talk"  the microphone goes out only while X or M is held
// A change of setting applies at once and unmutes, so the microphone isn't
// left muted in a mode with no way to unmute. X is free in the scenes that
// use this (Y toggles third person, B and A fly). label prefixes the log
// lines.
export fn voice_controls(voice: any, label: str) {
    let state = { button = "" held = { xr = false key = false } }
    fn apply() {
        let button = InputSettings.voice.button()
        if button == state.button { return }
        state.button = button
        voice.set_talking(false)
        voice.set_muted(false)
        if button == "push_to_talk" { voice.set_mode("push_to_talk") } else { voice.set_mode("voice_activation") }
        print("[" + label + "] voice chat button: " + button)
    }
    apply()
    // source: "xr" or "key", each tracked on its own so a held key's repeats
    // or both at once count as one press.
    fn press(source: str, down: bool) {
        if state.held[source] == down { return }
        state.held[source] = down
        if state.button == "push_to_talk" {
            voice.set_talking(state.held.xr || state.held.key)
            return
        }
        if !down { return }
        voice.set_muted(!voice.is_muted())
        let text = "on"
        if voice.is_muted() { text = "muted" }
        print("[" + label + "] microphone " + text)
    }
    on_global("DataEvent", fn(event) { if event == "InputSettingsChanged" { apply() } })
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonX" { press("xr", true) } })
    on_global("XrButtonUp", fn(event) { if event.control == "ButtonX" { press("xr", false) } })
    on_global("KeyDown", fn(event) { if event.code == "KeyM" { press("key", true) } })
    on_global("KeyUp", fn(event) { if event.code == "KeyM" { press("key", false) } })
}

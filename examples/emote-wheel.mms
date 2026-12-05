// Run with: cargo run --release -- load examples/emote-wheel.mms
// Keys 1–6 aim, Enter plays the highlighted expression, Escape clears it.
import { facial_emote_player, vroid_facial_emotes } from "../assets/components/animations/facial_emotes.mms"
import { emote_wheel } from "../assets/components/ui/emote_wheel.mms"

XR.off()
RendererSettings { window_size(960, 600) }
BGC.rgba(0.045, 0.055, 0.077, 1.0)
AL.rgb(0.53, 0.54, 0.59)
T.position(-2.0, 3.0, 3.0) { DL { intensity(0.9) } }
T.position(0.0, 1.42, 1.55) { C3D {} }

let model = GLTF.new("assets/models/bisket.glb") {}
T.position(0.36, 0.0, 0.0) {
    name = "emote_preview_avatar"
    model
}

let status = Text.sdf(true) { "Playing: none" C.rgba(0.81, 0.87, 1.0, 1.0) }
T.position(-0.73, 0.98, 0.15).scale(0.022, 0.022, 1.0) {
    Unlit {}
    Text.sdf(true) { "1-6  Aim    Enter  Play    Esc  Clear" C.rgba(0.81, 0.87, 1.0, 1.0) }
}
T.position(-0.73, 0.93, 0.15).scale(0.024, 0.024, 1.0) { Unlit {} status }

let presets = vroid_facial_emotes()
let play = facial_emote_player(model)
let wheel = emote_wheel(presets, fn(preset) {
    play(preset)
    status.set_text("Playing: " + preset.label)
}, null)

T.position(-0.39, 1.44, 0.15) { wheel.root }

let keys = ["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6"]
on_global("KeyUp", fn(event) {
    if event.code == "Enter" {
        wheel.confirm()
    } else if event.code == "Escape" {
        wheel.aim([0.0, 0.0])
        play(null)
        status.set_text("Playing: none")
    } else {
        for index in range(len(keys)) {
            if event.code == keys[index] {
                let angle = 2.0 * Math.pi * index / len(keys)
                wheel.aim([Math.sin(angle), Math.cos(angle)])
            }
        }
    }
})

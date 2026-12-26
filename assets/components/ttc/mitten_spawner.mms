import { f32, str, vec4 } from "types"
import { paw_print } from "../internal/paw.mms"
import { anime_surface } from "../materials/anime_surface.mms"

// The Mitten spawner as a panel on a wall: a green paw to send one more
// raider Mitten, a pink one to take one away, and the count over them. It
// works the control state's count (subway_control_state), so both players'
// panels and the host agree.
//
// Frame: the panel's middle on the wall, facing +Z.
type MittenSpawnerOptions = { name: str, control: any }

let REMOVE_TINT = [0.95, 0.55, 0.60, 1.0]
let ADD_TINT = [0.60, 0.95, 0.65, 1.0]

export fn mitten_spawner(options: MittenSpawnerOptions) -> any {
    let control = options.control
    let material = anime_surface()
    let count = Text { "" C.rgba(0.95, 0.85, 0.55, 1.0) }
    fn show() { count.set_text("Mittens " + control.state.mittens + "/" + control.state.max_mittens) }
    fn paw_button(label: str, x: f32, tint: vec4) -> any {
        let caption = Text { label C.rgba(0.9, 0.9, 0.92, 1.0) }
        let paw = paw_print(tint)
        return T.position(x, -0.05, 0.02) {
            name = options.name + "_" + label
            T.scale(0.26, 0.26, 0.05) {
                R.cube() { material C.rgba(0.18, 0.19, 0.22, 1.0) Raycastable.click_only() { interaction_priority(180) } }
            }
            T.position(0.0, 0.01, 0.028).scale(0.48, 0.48, 0.48) {
                Raycastable.disabled()
                paw
            }
            T.position(-0.06, -0.17, 0.0).scale(0.03, 0.03, 0.03) {
                Raycastable.disabled()
                caption
            }
        }
    }
    let remove_button = paw_button("Remove", -0.18, REMOVE_TINT)
    let add_button = paw_button("Add", 0.18, ADD_TINT)
    on(remove_button, "Click", fn(event) { control.remove_mitten() })
    on(add_button, "Click", fn(event) { control.add_mitten() })
    show()
    control.listen(fn(kind, index) { if kind == "mittens" { show() } })
    return T {
        name = options.name
        T.scale(0.76, 0.56, 0.03) { R.cube() { material C.rgba(0.30, 0.31, 0.35, 1.0) } }
        remove_button
        add_button
        T.position(-0.22, 0.17, 0.02).scale(0.05, 0.05, 0.05) {
            Raycastable.disabled()
            count
        }
    }
}

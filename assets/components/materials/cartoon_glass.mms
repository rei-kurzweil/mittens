import { f32 } from "types"

// Cartoon glass for windows and doors: fake reflections from a matcap
// sampled by the reflected view direction (glass-matcap.frag), soft
// diagonal streaks that slide across flat panes as you move. Pair it with
// its matcap texture on each pane (CARTOON_GLASS_MATCAP), and tint it with
// C.rgba. opacity (optional, 1.0) below one lets the inside show through
// (a transparent pass); brightness (optional, 1.0).
export let CARTOON_GLASS_MATCAP = "assets/textures/glass/cartoon-glass-matcap.png"

export fn cartoon_glass(opacity, brightness) {
    if opacity == null { opacity = 1.0 }
    if brightness == null { brightness = 1.0 }
    let definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/glass-matcap.frag")
        .inputs({ brightness: f32, opacity: f32 })
    return Material(definition).inputs({ brightness = brightness opacity = opacity })
}

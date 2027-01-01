import { f32, str } from "types"

// A small beige card saying which button does what: "press (B) to sit", the
// button as a round icon, a light grey disc in a black ring with its letter,
// larger than the words, in the middle. In no console's colours; a theme can
// come later. It faces +Z, its middle at the origin, and draws over the world.
//
// options: button (its letter), verb ("sit"), name (optional).
type ButtonPromptOptions = { button: str, verb: str, name?: str }

// A letter's cell is as wide as it's high.
let WORDS = 0.018
let LETTER = 0.036
let ICON = 0.052
let GAP = 0.010
let PAD_X = 0.018
let HEIGHT = 0.076
let CARD = [0.95, 0.91, 0.79]
let RING = [0.02, 0.02, 0.02]
let DISC = [0.82, 0.82, 0.82]
let INK = [0.10, 0.08, 0.06]

fn words(text: str, left: f32, size: f32, z: f32) -> any {
    return T.position(left, size / 2.0, z) {
        Text.sdf(true) { font_size(size) text C.rgba(INK[0], INK[1], INK[2], 1.0) Unlit {} }
    }
}

export fn button_prompt(options: ButtonPromptOptions) -> any {
    let name = "button_prompt"
    if options["name"] != null { name = options.name }
    let before = "press"
    let after = "to " + options.verb
    let inner = (len(before) + len(after)) * WORDS + ICON + 2.0 * GAP
    let width = inner + 2.0 * PAD_X
    let left = -inner / 2.0
    let icon = left + len(before) * WORDS + GAP + ICON / 2.0
    return T {
        name = name
        Raycastable.disabled()
        Selectable.off()
        Overlay {
            T.scale(width, HEIGHT, 1.0) { R.plane() { C.rgba(CARD[0], CARD[1], CARD[2], 1.0) Unlit {} } }
            words(before, left, WORDS, 0.002)
            T.position(icon, 0.0, 0.002).scale(ICON, ICON, 1.0) { R.circle_2d() { C.rgba(DISC[0], DISC[1], DISC[2], 1.0) Unlit {} } }
            T.position(icon, 0.0, 0.003).scale(ICON, ICON, 1.0) { R.annulus_2d() { C.rgba(RING[0], RING[1], RING[2], 1.0) Unlit {} } }
            words(options.button, icon - LETTER / 2.0, LETTER, 0.004)
            words(after, icon + ICON / 2.0 + GAP, WORDS, 0.002)
        }
    }
}

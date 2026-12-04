// A blanket laid over a mattress, a stand-in for a GLB model: a 3 cm thick
// sheet over the top, hanging 0.25 m down both sides and the foot, with its
// head end folded back as a lighter band. One combined mesh.
//
// The origin is on the mattress top at the middle of the blanket's head
// edge; it runs toward +Z (the foot). width and length: the mattress top it
// covers (the drop hangs outside that), e.g. 1.60 x 1.60.
// color: [r, g, b] (optional); fold: the folded band's [r, g, b] (optional).
// Returns its root T.
import { furniture_surface, piece } from "./furniture_parts.mms"

let THICK = 0.03
let DROP = 0.25
let FOLD = 0.30

export fn blanket(name, width, length, color, fold) {
    if color == null { color = [0.36, 0.42, 0.62] }
    if fold == null { fold = [0.92, 0.91, 0.88] }
    let m = furniture_surface()
    let hw = width / 2.0 + THICK
    let root = T {
        name = name
        Raycastable.disabled()
        CombineMesh {
            m
            // The top, from the fold to the foot.
            piece([0.0, THICK / 2.0, (FOLD + length) / 2.0], [width + 2.0 * THICK, THICK, length - FOLD], color, m)
            // The folded band at the head, a little raised.
            piece([0.0, THICK, FOLD / 2.0], [width + 2.0 * THICK, 2.0 * THICK, FOLD], fold, m)
            // The drop down each side and over the foot.
            for side in [-1.0, 1.0] {
                piece([side * (hw - THICK / 2.0), THICK - DROP / 2.0, length / 2.0], [THICK, DROP, length], color, m)
            }
            piece([0.0, THICK - DROP / 2.0, length + THICK / 2.0], [2.0 * hw, DROP, THICK], color, m)
        }
    }
    return root
}

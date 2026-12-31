import { f32, str, vec2 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"

// A sheet of paper lying flat with a note on it. text: the note, its lines
// broken with \n (columns: the longest line's letters). Its top is at -Z, so
// it reads from its +Z side. The origin is under its middle. Grabbable.
let THICKNESS = 0.0015
let MARGIN = 0.012

export fn paper_note(name: str, size: vec2, text: str, columns: f32) -> any {
    let letter = (size[0] - 2.0 * MARGIN) / columns
    let paper = anime_surface()
    let root = T {
        name = name
        Grabbable {}
        T.position(0.0, THICKNESS / 2.0, 0.0).scale(size[0], THICKNESS, size[1]) {
            R.cube() { paper C.rgba(0.97, 0.96, 0.91, 1.0) }
        }
        T.position(MARGIN - size[0] / 2.0, THICKNESS + 0.0008, MARGIN - size[1] / 2.0)
            .rotation(-Math.pi / 2.0, 0.0, 0.0).scale(letter, letter, letter) {
            Raycastable.disabled()
            Text { text C.rgba(0.10, 0.12, 0.28, 1.0) }
        }
    }
    return root
}

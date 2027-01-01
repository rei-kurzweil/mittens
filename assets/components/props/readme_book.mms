import { f32, str } from "types"
import { pickup_painted_metal } from "../materials/pickup_painted_metal.mms"
import { page_stack_material } from "../materials/page_stack.mms"

// A thick hardcover, README.md, lying closed on its back: shiny green boards
// and a spine set slightly in from their edges, round one white box whose
// sides are banded like pages. Grabbable; it stays where it's let go. Under a
// ReplicationScope other players see it move and can take it; its name is the
// id they know it by, so it must be the same for everyone. Without a scope it
// can be shared another way (ttc/train_readme.mms).
//
// The origin is under the middle of the back cover. The spine is at -X and
// the title's top at -Z, so someone standing on its +Z side can read it.
// Returns { root, width (X), thickness (Y), length (Z) }.
let WIDTH = 0.24
let LENGTH = 0.31
let THICKNESS = 0.085
let BOARD = 0.005
// How far the spine is in from the boards' edges, and the pages from theirs.
let SPINE_INSET = 0.004
let PAGE_INSET = 0.007
let GREEN = [0.05, 0.50, 0.20]
let TITLE = "README.md"
let TITLE_LETTERS = 9.0
let TITLE_COLOR = [0.96, 0.93, 0.78]

export fn readme_book(name: str) -> any {
    let cover = pickup_painted_metal()
    let paper = page_stack_material(48.0)
    let inner = THICKNESS - 2.0 * BOARD
    let spine_x = -WIDTH / 2.0 + SPINE_INSET + BOARD / 2.0
    let pages_from = spine_x + BOARD / 2.0
    let pages_to = WIDTH / 2.0 - PAGE_INSET
    let cover_letter = 0.0225
    let spine_letter = 0.029
    let root = T {
        name = name
        Grabbable {}
        Replicated.id(name) {}
        // Its size, for body slots and the truck's bed: let go where any of it
        // reaches one, not just its origin, it goes on.
        T.position(0.0, THICKNESS / 2.0, 0.0) { Zone.cube([WIDTH / 2.0, THICKNESS / 2.0, LENGTH / 2.0]) {} }
        for y in [BOARD / 2.0, THICKNESS - BOARD / 2.0] {
            T.position(0.0, y, 0.0).scale(WIDTH, BOARD, LENGTH) {
                R.cube() { cover C.rgba(GREEN[0], GREEN[1], GREEN[2], 1.0) }
            }
        }
        T.position(spine_x, THICKNESS / 2.0, 0.0).scale(BOARD, inner, LENGTH - 0.002) {
            R.cube() { cover C.rgba(GREEN[0], GREEN[1], GREEN[2], 1.0) }
        }
        T.position((pages_from + pages_to) / 2.0, THICKNESS / 2.0, 0.0)
            .scale(pages_to - pages_from, inner, LENGTH - 2.0 * PAGE_INSET) {
            R.cube() { paper C.rgba(0.98, 0.97, 0.94, 1.0) }
        }
        // Text runs right and down from its origin, a letter a unit.
        T {
            Raycastable.disabled()
            T.position(-TITLE_LETTERS * cover_letter / 2.0, THICKNESS + 0.0008, -0.07).rotation(-Math.pi / 2.0, 0.0, 0.0)
                .scale(cover_letter, cover_letter, cover_letter) {
                Text { TITLE C.rgba(TITLE_COLOR[0], TITLE_COLOR[1], TITLE_COLOR[2], 1.0) }
            }
            T.position(spine_x - BOARD / 2.0 - 0.0008, (THICKNESS + spine_letter) / 2.0, -TITLE_LETTERS * spine_letter / 2.0)
                .rotation(0.0, -Math.pi / 2.0, 0.0).scale(spine_letter, spine_letter, spine_letter) {
                Text { TITLE C.rgba(TITLE_COLOR[0], TITLE_COLOR[1], TITLE_COLOR[2], 1.0) }
            }
        }
    }
    return { root = root, width = WIDTH, thickness = THICKNESS, length = LENGTH }
}

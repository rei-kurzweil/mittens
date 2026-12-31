import { f32 } from "types"

// White paper whose side faces show a book's pages: `pages` light grey bands
// up a box's Y axis (assets/shaders/page-stack.frag).
let shared = { definition = null }

export fn page_stack_material(pages: f32) -> any {
    if shared.definition == null {
        shared.definition = MaterialDefinition(MaterialBase())
            .fragment("assets/shaders/page-stack.frag")
            .inputs({ pages: f32, band_strength: f32 })
    }
    return Material(shared.definition).inputs({ pages = pages, band_strength = 0.30 })
}

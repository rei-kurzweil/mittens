import { anime_surface } from "./materials/anime_surface.mms"

// A thick steel door that slides shut across an opening and back into the
// wall beside it. Solid while shut (it collides wherever it is). The origin
// is the middle of the door in its shut place; `slide` is where it goes to
// open, relative to that (into the wall: keep its thickness under the
// wall's, and it disappears there).
//
// options: name, size ([width, height, thickness]), slide ([x, y, z]),
// seconds (to open or shut, 1.2), color, stripe ([r, g, b]).
// Returns { root, shut(), open(), shut_now() (true while shut or closing),
// dispose() }.
// It starts open.
export fn blast_door(options) {
    let name = options.name
    let size = options.size
    let slide = options.slide
    let seconds = 1.2
    if options["seconds"] != null { seconds = options.seconds }
    let color = [0.34, 0.36, 0.40]
    if options["color"] != null { color = options.color }
    let stripe = [1.0, 0.78, 0.10]
    if options["stripe"] != null { stripe = options.stripe }
    let material = anime_surface()
    let slab = T.position(slide[0], slide[1], slide[2]) {
        name = name + "_slab"
        CombineMesh {
            material
            T.scale(size[0], size[1], size[2]) { R.cube() { C.rgba(color[0], color[1], color[2], 1.0) } }
            // Two caution bands on both faces.
            for band in [-0.25, 0.25] {
                T.position(0.0, band * size[1], 0.0).scale(size[0] - 0.04, 0.12, size[2] + 0.01) {
                    R.cube() { C.rgba(stripe[0], stripe[1], stripe[2], 1.0) }
                }
            }
        }
        T.scale(size[0], size[1], size[2]) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.6) {} }
        }
    }
    let state = { shut = false progress = 0.0 mover = null }
    fn place() {
        let open = 1.0 - state.progress
        slab.update_transform([slide[0] * open, slide[1] * open, slide[2] * open], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
    }
    // Ticks only while moving.
    state.mover = on(world, "FrameTick", fn(event) {
        let step = event.dt_sec / seconds
        if state.shut { state.progress = state.progress + step } else { state.progress = state.progress - step }
        if state.progress >= 1.0 {
            state.progress = 1.0
            state.mover.bypass(true)
        }
        if state.progress <= 0.0 {
            state.progress = 0.0
            state.mover.bypass(true)
        }
        place()
    })
    state.mover.bypass(true)
    fn shut() {
        state.shut = true
        state.mover.bypass(false)
    }
    fn open() {
        state.shut = false
        state.mover.bypass(false)
    }
    let root = T { name = name slab }
    return {
        root = root shut = shut open = open shut_now = fn() { return state.shut }
        // Before removing it: stop its ticking.
        dispose = fn() { state.mover.remove() }
    }
}

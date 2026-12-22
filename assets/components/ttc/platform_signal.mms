import { emissive_surface } from "../materials/emissive_surface.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { gaussian_glow_material, glow_point, keep_shared } from "../materials/glow_splat.mms"

// A subway wayside signal: round lenses stacked in a plain black head, no
// hoods, on a short post or (mount "wall") fixed to a tunnel wall. TTC's aspects top to bottom are red, yellow and green.
// The lit lens is emissive with a glow splat in front of it for its bloom,
// since the renderer is forward and has no post bloom. Unlit lenses are a
// dark tint of their colour.
//
// Level of detail: past BOXES metres the post and head are two boxes (a
// thin grey post, the head as one box; a wall mount only the head) and the
// lit splat; past SPLATS only the lit splat; past GONE nothing.
//
// Frame: the post's foot at the origin, the lenses facing local +Z.
// options: name, colors (optional [[r, g, b], ...] top to bottom; three by
// default, any count stacks), lit (optional index of the lit lens, 0 the
// top; -1 none; default 0), post (optional: the head's bottom, 0.6 m up),
// mount (optional "post", the default, or "wall": no post, the head's
// side against a wall on its +X), head_color (optional [r, g, b], black by
// default).
// Returns { root, set_aspect(index) }.
type PlatformSignalOptions = { name: str, colors?: any, lit?: f32, post?: f32, mount?: str, head_color?: vec3 }

let TTC_ASPECTS = [[1.0, 0.09, 0.05], [1.0, 0.68, 0.06], [0.10, 1.0, 0.38]]
let LENS = 0.16
let PITCH = 0.22
let HEAD_DEPTH = 0.18
let POST_RADIUS = 0.05
export let SIGNAL_HEAD_WIDTH: f32 = 0.26
let HEAD_COLOR = [0.035, 0.035, 0.04]
let POST_COLOR = [0.20, 0.20, 0.22]
let UNLIT = 0.12
let GLOW_RADIUS = 0.34
let GLOW_ALPHA = 0.55
let BOXES = 20.0
let SPLATS = 60.0
let GONE = 150.0

let shared = { lens = null body = null glare = null }
fn materials() -> any {
    if !shared.lens {
        shared.lens = keep_shared(emissive_surface())
        shared.body = keep_shared(anime_surface())
        shared.glare = keep_shared(gaussian_glow_material(1.6))
    }
    return shared
}

export fn platform_signal(options: PlatformSignalOptions) -> any {
    let m = materials()
    let colors = TTC_ASPECTS
    let lit = 0
    let post = 0.6
    let head = HEAD_COLOR
    if options.colors != null { colors = options.colors }
    if options.lit != null { lit = options.lit }
    if options.post != null { post = options.post }
    if options.head_color != null { head = options.head_color }
    let on_post = options.mount != "wall"
    let count = len(colors)
    let head_height = count * PITCH + 0.04
    let head_y = post + head_height / 2.0
    let face = HEAD_DEPTH / 2.0 + 0.002
    fn lens_y(i: f32) -> f32 { return post + head_height - 0.02 - (i + 0.5) * PITCH }

    // Each level's lit splats, one per lens; set_aspect shows the lit one.
    let halos = []
    fn splats(level: str) -> any {
        let group = T { name = options.name + "_splats_" + level }
        for i in range(count) {
            let c = colors[i]
            let halo = T.position(0.0, lens_y(i), face + 0.03) {
                m.glare
                glow_point(GLOW_RADIUS, [c[0], c[1], c[2], GLOW_ALPHA])
            }
            group.attach(halo)
            halos.push({ index = i node = halo })
        }
        return group
    }

    let full = T {
        name = options.name + "_full"
        CombineMesh {
            name = options.name + "_body"
            m.body
            if on_post { R.cylinder(POST_RADIUS, post, 12) { C.rgba(POST_COLOR[0], POST_COLOR[1], POST_COLOR[2], 1.0) } }
            T.position(0.0, head_y, 0.0).scale(SIGNAL_HEAD_WIDTH, head_height, HEAD_DEPTH) {
                R.cube() { C.rgba(head[0], head[1], head[2], 1.0) }
            }
        }
    }
    let lenses = []
    for i in range(count) {
        let c = colors[i]
        let on = T.position(0.0, lens_y(i), face).scale(LENS, LENS, 1.0) {
            name = options.name + "_lit_" + i
            R.circle_2d() { m.lens C.rgba(c[0], c[1], c[2], 1.0) }
        }
        let off = T.position(0.0, lens_y(i), face).scale(LENS, LENS, 1.0) {
            name = options.name + "_unlit_" + i
            R.circle_2d() { m.body C.rgba(c[0] * UNLIT, c[1] * UNLIT, c[2] * UNLIT, 1.0) }
        }
        full.attach(on)
        full.attach(off)
        lenses.push({ on = on off = off })
    }
    full.attach(splats("full"))

    let boxes = T {
        name = options.name + "_boxes"
        CombineMesh {
            m.body
            if on_post {
                T.position(0.0, post / 2.0, 0.0).scale(2.0 * POST_RADIUS, post, 2.0 * POST_RADIUS) {
                    R.cube() { C.rgba(POST_COLOR[0], POST_COLOR[1], POST_COLOR[2], 1.0) }
                }
            }
            T.position(0.0, head_y, 0.0).scale(SIGNAL_HEAD_WIDTH, head_height, HEAD_DEPTH) {
                R.cube() { C.rgba(head[0], head[1], head[2], 1.0) }
            }
        }
    }
    boxes.attach(splats("boxes"))
    let far = splats("far")

    let root = T {
        name = options.name
        Raycastable.disabled()
        T.position(0.0, head_y, 0.0) {
            LOD.radius(head_y) {
                T.position(0.0, -head_y, 0.0) { full }
                LOD.level(BOXES) { T.position(0.0, -head_y, 0.0) { boxes } }
                LOD.level(SPLATS) { T.position(0.0, -head_y, 0.0) { far } }
                LOD.level(GONE) {}
            }
        }
    }
    fn set_aspect(index: f32) {
        for i in range(count) {
            lenses[i].on.set_rendered(i == index)
            lenses[i].off.set_rendered(i != index)
        }
        for halo in halos { halo.node.set_rendered(halo.index == index) }
    }
    set_aspect(lit)
    return { root = root set_aspect = set_aspect }
}

import { f32, str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"

// Chain-link fence in 2 x 2 m panels, two ways to compare:
//   "mesh": the wires are tubes, every wire of a panel combined into one mesh.
//     All panels share that mesh, so a whole fence is one instanced draw. Crisp
//     up close; thinner than a pixel further off, it can shimmer.
//   "texture": one quad per panel (assets/shaders/chain-link.frag). The weave
//     is painted, and it fades to an even grey haze far away.
// Both have the same diamonds, and the same posts and rails.
//
// chain_link_fence(name, start, yaw, kinds): from `start` along local +X turned
// by yaw, one panel for each entry of kinds ("mesh" or "texture"). Solid.
export let FENCE_PANEL: f32 = 2.0

let DIAMOND = 0.1
let WIRE = 0.007
let GAP = 0.03
let POST = { radius = 0.035, height = 2.12 }
let RAIL = 0.022
let WIRE_COLOR = [0.76, 0.79, 0.82]
let STEEL = [0.66, 0.69, 0.72]
// The texture holds 4 diamonds each way.
let TEXTURE = "assets/textures/fences/chain-link.png"
let TILES = FENCE_PANEL / (4.0 * DIAMOND)

let shared = { steel = null, woven = null }
fn steel() -> any {
    if shared.steel == null { shared.steel = anime_surface() }
    return shared.steel
}
fn woven() -> any {
    if shared.woven == null {
        let definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/chain-link.frag")
            .inputs({ tiles: f32, lit_share: f32 })
        shared.woven = Material(definition).inputs({ tiles = TILES, lit_share = 0.6 })
    }
    return shared.woven
}

// One wire on a diagonal across the panel: x - y = offset, or mirrored. The two
// families lie one in front of the other.
fn wire(offset: f32, mirrored: bool) -> any {
    let size = FENCE_PANEL
    let x0 = Math.max(0.0, offset)
    let x1 = Math.min(size, size + offset)
    let length = (x1 - x0) * Math.sqrt(2.0)
    let x = x0
    let turn = -Math.pi / 4.0
    let z = WIRE / 2.0
    if mirrored {
        x = size - x0
        turn = -turn
        z = -z
    }
    return T.position(x, x0 - offset, z).rotation(0.0, 0.0, turn).scale(1.0, length, 1.0) {
        R.helix_tube(0.0, WIRE / 2.0, 1.0, 0.0, 0.0, 1, 4) { C.rgba(WIRE_COLOR[0], WIRE_COLOR[1], WIRE_COLOR[2], 1.0) }
    }
}

fn mesh_panel(name: str) -> any {
    let count = Math.floor(FENCE_PANEL / DIAMOND + 0.5)
    return CombineMesh {
        name = name
        steel()
        for i in range(2 * count - 1) {
            wire((i + 1 - count) * DIAMOND, false)
            wire((i + 1 - count) * DIAMOND, true)
        }
    }
}

fn texture_panel(name: str) -> any {
    return T.position(FENCE_PANEL / 2.0, FENCE_PANEL / 2.0, 0.0).scale(FENCE_PANEL, FENCE_PANEL, 1.0) {
        name = name
        // The alpha puts it in the see-through pass.
        R.plane() { woven() C.rgba(0.94, 0.97, 1.0, 0.99) Texture.with_uri(TEXTURE) TextureFiltering.linear() }
    }
}

fn post() -> any {
    return R.cylinder(POST.radius, POST.height, 10) { C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
}
fn rail(y: f32) -> any {
    return T.position(0.0, y, 0.0).rotation(0.0, 0.0, -Math.pi / 2.0) {
        R.cylinder(RAIL, FENCE_PANEL, 8) { C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
    }
}

export fn chain_link_fence(name: str, start: vec3, yaw: f32, kinds: any) -> any {
    let count = len(kinds)
    let length = count * FENCE_PANEL
    return T.position(start[0], start[1], start[2]).rotation(0.0, yaw, 0.0) {
        name = name
        T {
            Raycastable.disabled()
            for i in range(count) {
                T.position(i * FENCE_PANEL, 0.0, 0.0) {
                    CombineMesh {
                        name = name + "_frame_" + i
                        steel()
                        post()
                        rail(GAP)
                        rail(FENCE_PANEL + GAP)
                    }
                    T.position(0.0, GAP, 0.0) {
                        if kinds[i] == "mesh" { mesh_panel(name + "_mesh_" + i) }
                        else { texture_panel(name + "_texture_" + i) }
                    }
                }
            }
            T.position(length, 0.0, 0.0) { CombineMesh { name = name + "_last_post" steel() post() } }
        }
        T.position(length / 2.0, FENCE_PANEL / 2.0, 0.0) {
            Zone.cube([length / 2.0, FENCE_PANEL / 2.0, 0.06]) { Collidable.static().friction(0.5) {} }
        }
    }
}

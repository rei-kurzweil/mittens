// Shared parts for primitive furniture (stand-ins until GLB models replace
// them): one shared material per finish, and boxes for combined meshes.
// Each piece of furniture draws as one combined mesh per finish, so a room
// of it is a handful of draws.
import { anime_surface } from "../materials/anime_surface.mms"
import { matcap_metal } from "../materials/matcap_metal.mms"
import { keep_shared } from "../materials/glow_splat.mms"

export let CHROME_MATCAP = "assets/textures/pool/chrome-matcap.png"

let shared = { surface = null steel = null }

// The plain toon surface (leather, fabric, wood and plaster differ by colour).
export fn furniture_surface() {
    if !shared.surface { shared.surface = keep_shared(anime_surface()) }
    return shared.surface
}

// Brushed stainless steel: the pool rails' chrome matcap, a little darker.
export fn stainless_steel() {
    if !shared.steel { shared.steel = keep_shared(matcap_metal(0.8)) }
    return shared.steel
}

// A box from its centre and size, in a combined mesh's material.
export fn piece(position, size, color, material) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// A box's collision (static, drawn nothing).
export fn piece_solid(position, size) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

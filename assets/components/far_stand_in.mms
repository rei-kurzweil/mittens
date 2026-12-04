// Far stand-ins: a thing drawn in full near the viewer and, from `distance`
// metres on, as a few flat coloured boxes instead (LOD), for buildings and
// trees seen across a map. Every stand-in's boxes share one material, each
// thing's boxes are one combined mesh, and they have no collision: the full
// version's collision stays while it isn't drawn.
import { anime_surface } from "./materials/anime_surface.mms"
import { keep_shared } from "./materials/glow_splat.mms"

let shared = { material = null }
fn stand_in_material() {
    if !shared.material { shared.material = keep_shared(anime_surface()) }
    return shared.material
}

// name: for the LOD's transform. built: the full version, already placed at
// `origin` in the parent's frame (attach the result, not `built`).
// boxes: [{ position, size, color }], relative to origin. distance: where
// the boxes take over. radius: how far the thing reaches from origin
// (distances are measured to that sphere).
export fn far_stand_in(name, built, origin, boxes, distance, radius) {
    let m = stand_in_material()
    let lod = T.position(origin[0], origin[1], origin[2]) {
        name = name + "_lod"
        LOD.radius(radius) {
            T.position(-origin[0], -origin[1], -origin[2]) { built }
            LOD.level(distance) {
                T {
                    name = name + "_far"
                    Raycastable.disabled()
                    CombineMesh {
                        m
                        for b in boxes {
                            T.position(b.position[0], b.position[1], b.position[2]).scale(b.size[0], b.size[1], b.size[2]) {
                                R.cube() { m C.rgba(b.color[0], b.color[1], b.color[2], 1.0) }
                            }
                        }
                    }
                }
            }
        }
    }
    return lod
}

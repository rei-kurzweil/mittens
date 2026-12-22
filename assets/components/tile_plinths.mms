import { cartoon_grass } from "./materials/cartoon_grass.mms"
import { pool_tile_material } from "./materials/pool_tiles.mms"

// Large tile plinths: blocks PLINTH_UNIT metres on a side with tile sides
// and grass tops, drawn as the Radio Tower station's shell is (the same box
// shell, tile and grass, and baked vertex AO), solid to stand on. Buildings
// go on them later.
//
// plinths: [{ corner, blocks }]. corner ([x, y, z]) is the plinth's main
// top at its least x and z; blocks are [x, y, z, w, h, d] in units from
// that corner, y up: a 2x1x2 plinth is [[0, -1, 0, 2, 1, 2]] (its top at
// corner y), and a 1x1x1 block stacked on half a 2x1x1 one adds
// [0, 0, 0, 1, 1, 1]. Every block reaches OVERLAP below its bottom, so a
// block stacked on another joins it as the station's masses join.
// Returns the root (attach it).
export let PLINTH_UNIT: f32 = 15.0
let AO_WIDTH = 1.1
let OVERLAP = 0.1
let TILES = "assets/textures/pool/white-tiles-surface.png"
let GRASS = "assets/textures/grass/cartoon-grass-tufts.png"

export fn tile_plinths(name: str, plinths: any) -> any {
    let tile = pool_tile_material("middle", 0.4, 0.45, 0.0, 0.55)
    let grass = cartoon_grass("middle", {
        albedo = [0.54, 0.72, 0.43] shade_color = [0.38, 0.45, 0.53] vertex_ao = 0.55
    })
    let walls = name + "_tiles"
    let tops = name + "_grass"
    let root = T { name = name tile grass }
    let boxes = []
    for plinth in plinths {
        let c = plinth.corner
        for b in plinth.blocks {
            boxes.push({
                min = [c[0] + b[0] * PLINTH_UNIT, c[1] + b[1] * PLINTH_UNIT - OVERLAP, c[2] + b[2] * PLINTH_UNIT]
                max = [c[0] + (b[0] + b[3]) * PLINTH_UNIT, c[1] + (b[1] + b[4]) * PLINTH_UNIT, c[2] + (b[2] + b[5]) * PLINTH_UNIT]
                faces = [walls, walls, walls, tops, walls, walls]
            })
        }
    }
    let surfaces = {}
    surfaces[walls] = { material = tile texture = TILES color = [0.78, 0.85, 0.90, 1.0] uv_x = true }
    surfaces[tops] = { material = grass texture = GRASS uv_x = true }
    on(root, "DataEvent", fn(event) {
        if event == "BoxShellReady" { Geometry.bake_vertex_ao(root, { width = AO_WIDTH channel = "uv_x" }) }
    })
    Geometry.box_shell(root, { boxes = boxes surfaces = surfaces })
    return root
}

import { anime_surface } from "../materials/anime_surface.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { span, draw, solid, glide_solid, tread_solid, wall_pieces, gable_roof } from "./house_parts.mms"
import { apartment_floors } from "./apartment_floors.mms"
import { keep_shared } from "../materials/glow_splat.mms"

// A low-rise apartment building: a few storeys, clusters of windows on
// every floor, front (+Z) balconies on the upper floors reached through a
// balcony door, an entrance on the ground floor, a straight stair inside
// along the back wall up through every floor, and a gable roof (its ridge
// along X). Boxes, solid where they should be. The origin is the middle of
// its footprint on the ground; yaw turns it about Y.
//
// options (all optional): width (16), depth (10), floors (3), storey (3.0),
// color, trim, roof ([r, g, b]), rise (2.2), material, apartments_for (a
// player's movement root: split the storeys into furnished apartments
// drawn only while that player is in or beside the building; see
// apartment_floors.mms).
// The root has show_grids(on) on it with apartments (the floors' alignment
// grids, off by default).
//
// low_rise_building_lod(name, origin, yaw, options, lod) is the same
// building with levels of detail, measured from a sphere round it: in full
// up close (windows, stair, furnished floors on their own room graph), its
// basic shape from lod.shape metres (the mass, door, window bands,
// balconies and roof), a box from lod.box, nothing from lod.hide. Only the
// full level collides, at every distance. lod is optional
// (LOW_RISE_LOD).
export let LOW_RISE_LOD = { shape = 30.0 box = 80.0 hide = 220.0 }

// Settings shared by both builders, from options.
fn low_rise_spec(options) {
    let spec = { width = 16.0 depth = 10.0 floors = 3 storey = 3.0 color = [0.90, 0.88, 0.82]
        trim = [0.50, 0.52, 0.56] roof = [0.40, 0.44, 0.52] rise = 2.2 slab = 0.2 }
    if options {
        for key in ["width", "depth", "floors", "storey", "color", "trim", "roof", "rise"] {
            if options[key] != null { spec[key] = options[key] }
        }
    }
    return spec
}

// A balcony off each upper floor's balcony door: floor slab, front rail and
// two side rails.
fn balcony_spans(spec) {
    let hd = spec.depth / 2.0
    let out = []
    for floor in range(1, spec.floors) {
        let fy = floor * spec.storey
        out.push(span(-1.6, 1.6, fy, fy + spec.slab, hd, hd + 1.4))
        out.push(span(-1.6, 1.6, fy + spec.slab, fy + 1.1, hd + 1.32, hd + 1.4))
        out.push(span(-1.6, -1.52, fy + spec.slab, fy + 1.1, hd, hd + 1.4))
        out.push(span(1.52, 1.6, fy + spec.slab, fy + 1.1, hd, hd + 1.4))
    }
    return out
}

// The stand-in levels' one material, shared by every building.
let shared = { material = null }
fn stand_in_material() {
    if !shared.material { shared.material = keep_shared(anime_surface()) }
    return shared.material
}
export fn low_rise_building(name, origin, yaw, options) {
    let width = 16.0
    let depth = 10.0
    let floors = 3
    let storey = 3.0
    let color = [0.90, 0.88, 0.82]
    let trim = [0.50, 0.52, 0.56]
    let roof = [0.40, 0.44, 0.52]
    let rise = 2.2
    let material = null
    if options {
        if options["width"] != null { width = options.width }
        if options["depth"] != null { depth = options.depth }
        if options["floors"] != null { floors = options.floors }
        if options["storey"] != null { storey = options.storey }
        if options["color"] != null { color = options.color }
        if options["trim"] != null { trim = options.trim }
        if options["roof"] != null { roof = options.roof }
        if options["rise"] != null { rise = options.rise }
        if options["material"] != null { material = options.material }
    }
    let apartments_for = null
    if options && options["apartments_for"] != null { apartments_for = options.apartments_for }
    if !material { material = anime_surface() }
    // Textured by world position: the walls, and shingles on the roof.
    let walls_surface = ground_surface("concrete", "far")
    let roof_surface = ground_surface("shingles", "far")
    let t = 0.24
    let slab = 0.2
    let hw = width / 2.0
    let hd = depth / 2.0
    let top = floors * storey
    // The stair: along the back wall, rising +X from stair_x; its floor
    // openings above it.
    let steps = 17
    let rise_step = storey / steps
    let tread = 0.28
    let stair_x = -hw + 1.0
    let stair_width = 1.2
    let stair_z = [-hd + t, -hd + t + stair_width]
    let hole = [stair_x, stair_x + steps * tread, -hd + t, -hd + t + stair_width + 0.4]

    let walls = []
    let slabs = []
    let steps_drawn = []
    let fine = []
    let balconies = []
    for floor in range(floors) {
        let y0 = floor * storey + slab
        let y1 = (floor + 1) * storey
        fn window(center) { return { center = center width = 0.9 bottom = y0 + 0.9 top = y0 + 2.2 } }
        // Clusters of two windows either side, a door in the middle: the
        // entrance on the ground floor, the balcony door above.
        let front = [window(-hw + 1.8), window(-hw + 2.9), window(-3.2), window(-2.1),
            { center = 0.0 width = 1.2 bottom = y0 top = y0 + 2.2 }, window(2.1), window(3.2), window(hw - 2.9), window(hw - 1.8)]
        let back = [window(-1.6), window(-0.5), window(0.6), window(hw - 2.9), window(hw - 1.8)]
        let sides = [window(-1.0), window(0.1)]
        for piece in wall_pieces("x", hd - t / 2.0, -hw, hw, y0, y1, t, front) { walls.push(piece) }
        for piece in wall_pieces("x", -hd + t / 2.0, -hw, hw, y0, y1, t, back) { walls.push(piece) }
        for x in [-hw + t / 2.0, hw - t / 2.0] {
            for piece in wall_pieces("z", x, -hd + t, hd - t, y0, y1, t, sides) { walls.push(piece) }
        }
        // The floor under this storey: the ground floor solid; upper ones
        // open over the stair below.
        let fy = floor * storey
        if floor == 0 {
            slabs.push(span(-hw, hw, 0.0, slab, -hd, hd))
        } else {
            slabs.push(span(-hw, hw, fy, fy + slab, hole[3], hd))
            slabs.push(span(-hw, hole[0], fy, fy + slab, -hd, hole[3]))
            slabs.push(span(hole[1], hw, fy, fy + slab, -hd, hole[3]))
        }
        // The stair up from this floor to the next (not from the top one).
        if floor < floors - 1 {
            for i in range(steps) {
                let x0 = stair_x + i * tread
                steps_drawn.push(span(x0, x0 + tread, fy + slab, fy + slab + (i + 1) * rise_step, stair_z[0], stair_z[1]))
                for k in range(5) {
                    let f0 = x0 + k * tread / 5.0
                    fine.push(span(f0, f0 + tread / 5.0, fy + slab, fy + slab + (i + (k + 1) / 5.0) * rise_step,
                        stair_z[0], stair_z[1]))
                }
            }
        }
    }
    for part in balcony_spans({ depth = depth floors = floors storey = storey slab = slab }) { balconies.push(part) }
    let ceiling = span(-hw, hw, top, top + slab, -hd, hd)
    let roof_part = gable_roof(name + "_roof", width, depth, top + slab, rise, 0.5, roof, roof_surface.material, roof_surface.uri)
    let building = T.position(origin[0], origin[1], origin[2]).rotation(0.0, yaw, 0.0) {
        name = name
        CombineMesh {
            walls_surface.material
            Texture.with_uri(walls_surface.uri)
            TextureFiltering.linear()
            for part in walls { draw(part, color) }
        }
        CombineMesh {
            material
            for part in slabs { draw(part, trim) }
            for part in steps_drawn { draw(part, trim) }
            for part in balconies { draw(part, trim) }
            draw(ceiling, color)
        }
        roof_part
        for part in walls { solid(part) }
        for part in slabs { solid(part) }
        for part in fine { glide_solid(part) }
        for part in steps_drawn { tread_solid(part) }
        for part in balconies { solid(part) }
        solid(ceiling)
    }
    if apartments_for {
        let interiors = apartment_floors(name, { width = width depth = depth storey = storey floors = floors slab = slab wall = t },
            apartments_for)
        building.attach(interiors.root)
        building.show_grids = interiors.show_grids
    }
    return building
}

export fn low_rise_building_lod(name, origin, yaw, options, lod) {
    if !lod { lod = LOW_RISE_LOD }
    let spec = low_rise_spec(options)
    let m = stand_in_material()
    let hw = spec.width / 2.0
    let hd = spec.depth / 2.0
    let top = spec.floors * spec.storey + spec.slab
    let dark = [0.22, 0.24, 0.28]
    let full = low_rise_building(name, [0.0, 0.0, 0.0], 0.0, options)
    // The basic shape: the mass, the entrance, a window band along front
    // and back on every floor, the balconies and the roof.
    let bands = []
    for floor in range(spec.floors) {
        let y0 = floor * spec.storey + spec.slab
        bands.push(span(-hw + 1.2, hw - 1.2, y0 + 0.9, y0 + 2.2, hd, hd + 0.02))
        bands.push(span(-hw + 1.2, hw - 1.2, y0 + 0.9, y0 + 2.2, -hd - 0.02, -hd))
    }
    let shape = T {
        name = name + "_shape"
        Raycastable.disabled()
        CombineMesh {
            m
            draw(span(-hw, hw, 0.0, top, -hd, hd), spec.color)
            draw(span(-0.6, 0.6, spec.slab, spec.slab + 2.2, hd, hd + 0.03), dark)
            for part in bands { draw(part, dark) }
            for part in balcony_spans(spec) { draw(part, spec.trim) }
        }
        gable_roof(name + "_shape_roof", spec.width, spec.depth, top, spec.rise, 0.5, spec.roof, m, null)
    }
    let block = T {
        name = name + "_box"
        Raycastable.disabled()
        CombineMesh {
            m
            draw(span(-hw, hw, 0.0, top, -hd, hd), spec.color)
            draw(span(-hw - 0.2, hw + 0.2, top, top + spec.rise * 0.6, -hd - 0.2, hd + 0.2), spec.roof)
        }
    }
    return T.position(origin[0], origin[1], origin[2]).rotation(0.0, yaw, 0.0) {
        name = name + "_lod"
        LOD.radius(Math.max(hw, hd + 1.4)) {
            full
            LOD.level(lod.shape) { shape }
            LOD.level(lod.box) { block }
            LOD.level(lod.hide) {}
        }
    }
}

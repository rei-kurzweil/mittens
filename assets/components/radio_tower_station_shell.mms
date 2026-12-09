import { cartoon_grass } from "./materials/cartoon_grass.mms"
import { pool_tile_material } from "./materials/pool_tiles.mms"
import { subway_pool_footprint } from "./towns/subway_loop_layout.mms"

let SKIN = 0.18
let MARGIN = 0.42
let AO_WIDTH = 1.1
let TILES = "assets/textures/pool/white-tiles-surface.png"

fn bounds(x0, x1, y0, y1, z0, z1) {
    return { min = [x0, y0, z0] max = [x1, y1, z1] }
}

// Each mass follows an authored room or connector in subway coordinates.
// Overlap at the junctions leaves the doors and stairs clear.
export fn radio_tower_station_bounds(layout) {
    let hall = layout.hall
    let stairs = layout.stairwell
    let upper = layout.upper
    let wing = layout.security
    let boiler = layout.boiler.room
    let boiler_hall = layout.boiler.hall
    let desk = wing.room
    let desk_back = desk.x - desk.depth / 2.0
    let desk_door = desk.x + desk.depth / 2.0
    let vent_z = (boiler.min_z + boiler.max_z) * 0.5
    let vent_start = desk.z + desk.width / 2.0 - 1.0
    let wash = wing.washroom
    let leg = wing.washroom_hall
    let bend = wing.pool_hall
    let pool = subway_pool_footprint(layout)
    let service_top = wing.ceiling + MARGIN
    let upper_base = upper.floor - 1.0
    let lower = bounds(hall.min_x - MARGIN, hall.max_x + MARGIN, 0.0, upper.floor + 0.12,
        hall.min_z - MARGIN, hall.max_z + MARGIN)
    let tunnel = bounds(upper.tunnel_min_x - MARGIN, upper.tunnel_max_x + MARGIN, upper_base,
        upper.ceiling + 1.12, upper.min_z, upper.max_z + MARGIN)
    let pool_hall = bounds(pool.x0 - 0.08, pool.x1 + 0.08, pool.floor - 1.52, pool.top + 0.10,
        pool.z0 - 0.08, pool.z1 + 0.08)
    pool_hall.facade = true
    return { lower = lower tunnel = tunnel volumes = [
        lower,
        bounds(stairs.min_x - MARGIN, stairs.max_x + MARGIN, 0.0, upper.floor + 0.18, stairs.min_z - MARGIN, stairs.max_z + MARGIN),
        bounds(upper.hall.min_x - MARGIN, upper.hall.max_x + MARGIN, upper_base, upper.ceiling + 1.12,
            upper.hall.min_z - MARGIN, upper.hall.max_z + MARGIN),
        tunnel,
        bounds(desk_door - 0.12, wing.stair_top_x + 0.12, 0.0, service_top, wing.min_z - MARGIN, wing.max_z + MARGIN),
        bounds(wing.stair_top_x - 0.12, upper.hall.min_x + 0.12, upper_base, service_top, wing.min_z - MARGIN, wing.max_z + MARGIN),
        bounds(desk_back - MARGIN, desk_door + MARGIN, 0.0, desk.height + MARGIN,
            desk.z - desk.width / 2.0 - MARGIN, desk.z + desk.width / 2.0 + MARGIN),
        bounds(desk_back - 1.30, desk_back + 0.05, 0.0, 0.95, vent_z - 0.55, vent_start + 0.55),
        bounds(desk_back - 1.30, boiler.min_x + 0.05, 0.0, 0.95, vent_z - 0.55, vent_z + 0.55),
        bounds(boiler.min_x - MARGIN, boiler.max_x + MARGIN, boiler.floor, boiler.ceiling + MARGIN,
            boiler.min_z - MARGIN, boiler.max_z + MARGIN),
        bounds((boiler.min_x + boiler.max_x) / 2.0 - 1.1, (boiler.min_x + boiler.max_x) / 2.0 + 1.1,
            boiler.ceiling - 2.9, boiler.ceiling + 0.12, boiler.min_z - 3.55, boiler.min_z + 0.10),
        bounds(boiler_hall.min_x - MARGIN, boiler_hall.max_x + MARGIN, upper_base, service_top,
            wing.max_z - 0.12, boiler_hall.max_z + MARGIN),
        bounds(boiler.max_x - 0.12, boiler_hall.min_x + MARGIN, upper_base, service_top,
            boiler_hall.min_z - MARGIN, boiler_hall.max_z + MARGIN),
        bounds(leg.min_x - MARGIN, leg.max_x + MARGIN, upper_base, service_top, leg.min_z - MARGIN, leg.max_z + MARGIN),
        bounds(leg.max_x - 0.12, upper.hall.min_x + 0.12, upper_base, service_top,
            wing.link.min_z - MARGIN, wing.link.max_z + MARGIN),
        bounds(wash.x - wash.depth / 2.0 - MARGIN, wash.x + wash.depth / 2.0 + MARGIN, upper.platform_top - 2.6, service_top,
            wash.z - wash.width / 2.0 - MARGIN, wash.z + wash.width / 2.0 + MARGIN),
        bounds(bend.min_x - 0.14, leg.min_x + 0.12, upper_base, service_top, bend.min_z - MARGIN, bend.max_z + MARGIN),
        pool_hall,
    ] }
}

fn shadow_intervals(lo, hi, contact_lo, contact_hi) {
    let cuts = [lo]
    for at in [contact_lo - 0.5 * AO_WIDTH, contact_lo, contact_hi, contact_hi + 0.5 * AO_WIDTH] {
        if at - lo >= 0.0001 && hi - at >= 0.0001 { cuts.push(at) }
    }
    cuts.push(hi)
    return cuts
}

fn cut_rect(rect, cut, out, shadow) {
    let a0 = Math.max(rect[0], cut[0])
    let a1 = Math.min(rect[1], cut[1])
    let b0 = Math.max(rect[2], cut[2])
    let b1 = Math.min(rect[3], cut[3])
    if a1 - a0 < 0.0001 || b1 - b0 < 0.0001 { out.push(rect) return }
    if a0 > rect[0] { out.push([rect[0], a0, rect[2], rect[3]]) }
    if a1 < rect[1] { out.push([a1, rect[1], rect[2], rect[3]]) }
    if b0 > rect[2] { out.push([a0, a1, rect[2], b0]) }
    if b1 < rect[3] { out.push([a0, a1, b1, rect[3]]) }
    if shadow {
        let a = shadow_intervals(a0, a1, shadow[0], shadow[1])
        let b = shadow_intervals(b0, b1, shadow[2], shadow[3])
        for i in range(len(a) - 1) {
            for j in range(len(b) - 1) { out.push([a[i], a[i + 1], b[j], b[j + 1]]) }
        }
    }
}

fn cover(rects, cut, shadow) {
    let open = []
    for rect in rects { cut_rect(rect, cut, open, shadow) }
    return open
}

fn project(volume, a, b) {
    return [volume.min[a], volume.max[a], volume.min[b], volume.max[b]]
}

fn face(volumes, index, axis, direction, openings) {
    let part = volumes[index]
    let edge = part.min
    if direction > 0 { edge = part.max }
    let plane = edge[axis]
    let a = (axis + 1) % 3
    let b = (axis + 2) % 3
    let rects = [project(part, a, b)]
    let occluders = []
    for i in range(len(volumes)) {
        if i == index { continue }
        let other = volumes[i]
        let crosses = other.min[axis] <= plane && other.max[axis] > plane
        let same_face = other.max[axis] == plane
        let height = other.max[axis] - plane
        if direction < 0 {
            crosses = other.min[axis] < plane && other.max[axis] >= plane
            same_face = other.min[axis] == plane
            height = plane - other.min[axis]
        }
        let cut = project(other, a, b)
        if crosses {
            rects = cover(rects, cut, null)
            occluders.push({ rect = cut strength = Math.min(height / AO_WIDTH, 1.0) })
        } else if same_face && i < index { rects = cover(rects, cut, null) }
    }
    for opening in openings {
        if opening.axis == axis && opening.plane == plane { rects = cover(rects, opening.rect, null) }
    }
    return { axis = axis side = direction plane = plane rects = rects occluders = occluders }
}

fn collision_panels(face) {
    let axis = face.axis let side = face.side let plane = face.plane
    let a = (axis + 1) % 3 let b = (axis + 2) % 3
    let panels = []
    for rect in face.rects {
        let lo = [0.0, 0.0, 0.0]
        let hi = [0.0, 0.0, 0.0]
        let thickness = side * SKIN
        if axis == 1 && side > 0.0 { thickness = -SKIN }
        lo[axis] = Math.min(plane, plane + thickness)
        hi[axis] = Math.max(plane, plane + thickness)
        lo[a] = rect[0] lo[b] = rect[2]
        hi[a] = rect[1] hi[b] = rect[3]
        panels.push({ min = lo max = hi })
    }
    return panels
}

fn solid_panel(part) {
    let lo = part.min let hi = part.max
    return T.position((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0)
        .scale(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

fn vertex_ao(a, b, occluders) {
    let ao = 0.0
    for entry in occluders {
        let r = entry.rect
        let da = Math.max(0.0, Math.max(r[0] - a, a - r[1]))
        let db = Math.max(0.0, Math.max(r[2] - b, b - r[3]))
        let fade = Math.max(0.0, 1.0 - Math.sqrt(da * da + db * db) / AO_WIDTH)
        ao = Math.max(ao, entry.strength * fade)
    }
    return ao
}

fn quad(face, rect, side, occluders, tint) {
    let axis = face.axis
    let a = (axis + 1) % 3 let b = (axis + 2) % 3
    let center = [0.0, 0.0, 0.0]
    center[axis] = face.plane
    center[a] = (rect[0] + rect[1]) * 0.5
    center[b] = (rect[2] + rect[3]) * 0.5
    // The quad's +X and +Y axes in face coordinates, ordered to keep its outward winding.
    let pitch = 0.0 let yaw = 0.0
    let swap = axis != 2
    let flip_u = side < 0.0
    let flip_v = false
    if axis == 0 { yaw = side * Math.pi / 2.0 flip_u = side > 0.0 }
    if axis == 1 { pitch = -side * Math.pi / 2.0 flip_u = false flip_v = side > 0.0 }
    if axis == 2 && side < 0.0 { yaw = Math.pi }
    let u0 = 0 let u1 = 1 let v0 = 2 let v1 = 3
    if swap { u0 = 2 u1 = 3 v0 = 0 v1 = 1 }
    if flip_u { let first = u0 u0 = u1 u1 = first }
    if flip_v { let first = v0 v0 = v1 v1 = first }
    let ao = []
    for corner in [[u0, v0], [u1, v0], [u1, v1], [u0, v1]] {
        if swap { ao.push(vertex_ao(rect[corner[1]], rect[corner[0]], occluders)) }
        else { ao.push(vertex_ao(rect[corner[0]], rect[corner[1]], occluders)) }
    }
    return T.position(center[0], center[1], center[2]).rotation(pitch, yaw, 0.0)
        .scale(Math.abs(rect[u1] - rect[u0]), Math.abs(rect[v1] - rect[v0]), 1.0) {
        R.plane() {
            C.rgba(tint[0], tint[1], tint[2], 1.0)
            UV.uv(ao[0], 0.0).uv(ao[1], 0.0).uv(ao[2], 0.0).uv(ao[3], 0.0)
        }
    }
}

fn shade_rectangles(face) {
    let rects = face.rects
    // Insert edges at the contact, halfway out, and at the falloff limit on
    // both axes. The intermediate vertices sample the rounded diagonal fade.
    for entry in face.occluders {
        let r = entry.rect
        rects = cover(rects, [r[0] - AO_WIDTH, r[1] + AO_WIDTH, r[2] - AO_WIDTH, r[3] + AO_WIDTH], r)
    }
    return rects
}

export fn radio_tower_station_shell(fit, layout) {
    // Cut the lower portals along X and the upper portal along Z.
    let track_z = layout.straight_z
    let half = layout.tunnel.half_width
    let openings = [
        { axis = 0 plane = fit.lower.min[0] rect = [0.0, layout.tunnel.height, track_z - half, track_z + half] },
        { axis = 0 plane = fit.lower.max[0] rect = [0.0, layout.tunnel.height, track_z - half, track_z + half] },
        { axis = 2 plane = fit.tunnel.min[2] rect = [layout.upper.tunnel_min_x, layout.upper.tunnel_max_x, layout.upper.floor, layout.upper.ceiling] },
    ]
    let walls = []
    let roofs = []
    let facades = []
    let solids = []
    for i in range(len(fit.volumes)) {
        for axis in [0, 1, 2] {
            for side in [-1.0, 1.0] {
                let panel = face(fit.volumes, i, axis, side, openings)
                if fit.volumes[i]["facade"] && axis != 1 { facades.push(panel) }
                else {
                    walls.push(panel)
                    for part in collision_panels(panel) { solids.push(part) }
                }
                if axis == 1 && side > 0.0 { roofs.push(panel) }
            }
        }
    }

    let tile_color = [0.78, 0.85, 0.90]
    let tile = pool_tile_material("middle", 0.4, 0.45, 0.0, 0.55)
    let grass = cartoon_grass("middle", { albedo = [0.54, 0.72, 0.43] shade_color = [0.38, 0.45, 0.53] vertex_ao = 0.55 })
    // The pool's real walls replace the facade when it loads, exposing the clerestory.
    let pool_facade = T {
        name = "radio_tower_pool_facade"
        Raycastable.disabled()
        CombineMesh {
            tile
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for panel in facades {
                for rect in shade_rectangles(panel) { quad(panel, rect, panel.side, panel.occluders, tile_color) }
            }
        }
    }
    let root = T {
        name = "radio_tower_station_shell"
        pool_facade
        for part in solids { solid_panel(part) }
        CombineMesh {
            name = "radio_tower_station_pool_tiles"
            tile
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for panel in walls {
                if panel.axis != 1 || panel.side < 0.0 {
                    for rect in shade_rectangles(panel) { quad(panel, rect, panel.side, panel.occluders, tile_color) }
                }
                for rect in panel.rects { quad(panel, rect, -panel.side, [], tile_color) }
            }
        }
        CombineMesh {
            name = "radio_tower_station_grass_roofs"
            grass
            Texture.with_uri("assets/textures/grass/cartoon-grass-tufts.png")
            TextureFiltering.linear()
            for roof in roofs {
                for rect in shade_rectangles(roof) { quad(roof, rect, 1.0, roof.occluders, [1.0, 1.0, 1.0]) }
            }
        }
    }
    return { root = root pool_facade = pool_facade }
}

// The world of examples/dreams-of-fountains.mms and its night version
// (examples/fountain-night-motion-blending.mms): a lathed three-tier
// fountain in a round pond, on a floating 2x1 platform (dirt sides, a grassy
// top with pool tiles round the fountain and a tiled walkway to its far
// end). Pool-tile platforms stand round it at scattered heights, each with a
// tiled walkway round its edge and grass inside, deep enough to overlap
// vertically so metal trusses join neighbours side to side; one truss climbs
// from the central platform's far end to the nearest of them. Three taller
// tiled towers stand behind the fountain (from the spawn), so the pond has
// something tall to reflect, their tops joined by two trusses whose lit bars
// glow. The pond's water heaves (MaterialBase.wave_grid) and reflects all
// this from a CubeCamera baked once, 1.5 m above the water between the
// fountain and the spawn (not inside the fountain, or it would vanish from
// its own reflection): one texture read a pixel, no extra views per frame,
// in either eye.
//
// Platforms are built from single-sided quads (R.plane), one CombineMesh per
// material: tiles and grass split each top without overlapping, and the
// bodies are sides and a bottom only, so nothing is drawn under a top.
//
// The fountain and its rim are stone in the generic anime light ramp
// (anime_surface.frag, a custom MaterialBase()), with a wide ramp so the
// lathed curves keep their gradation.
//
// The sky and the lights belong to the scene; a look only colours the world
// to match them (and names its key light, so the trusses glow on that side).
// The spawn the scenes use is [4.5, 0.0, 0.0], facing the fountain (-x).
import { f32, vec3, cube } from "types"
import { pool_tile_material } from "./materials/pool_tiles.mms"
import { anime_surface_definition } from "./materials/anime_surface.mms"
import { ground_surface } from "./materials/ground_surfaces.mms"
import { cartoon_grass } from "./materials/cartoon_grass.mms"
import { truss, truss_span, truss_glow } from "./truss.mms"
import { radio_tower_passage } from "./radio_tower_platforms.mms"
import { gaussian_glow_material } from "./materials/glow_splat.mms"

type FountainLook = {
    light: vec3
    glow_color: vec4
    steel_shade: vec3
    steel_rim: vec3
    stone_shade: vec3
    stone_rim: vec3
    pond_rim_color: vec3
    fountain_color: vec3
    tile_color: vec3
    grass_albedo: vec3
    grass_shade: vec3
    water_color: vec3
    reflection_floor: f32
}

// Dawn: gold glow and warm rims; light is the direction to the sun.
export fn fountain_dawn_look(light: vec3) -> FountainLook {
    return {
        light = light
        glow_color = [1.0, 0.62, 0.22, 1.0]
        steel_shade = [0.34, 0.30, 0.42] steel_rim = [1.0, 0.86, 0.66]
        stone_shade = [0.40, 0.34, 0.44] stone_rim = [1.0, 0.86, 0.66]
        pond_rim_color = [0.62, 0.60, 0.56] fountain_color = [0.80, 0.78, 0.72]
        tile_color = [0.92, 0.94, 0.96]
        grass_albedo = [0.80, 0.88, 0.56] grass_shade = [0.50, 0.52, 0.56]
        water_color = [0.66, 0.50, 0.42] reflection_floor = 0.55
    }
}

// Night: lilac glow, cool blue rims, blue-grey grass and deep blue water
// that reflects more of the sky. light is the direction to the moon.
export fn fountain_night_look(light: vec3) -> FountainLook {
    return {
        light = light
        glow_color = [0.80, 0.62, 1.0, 0.9]
        steel_shade = [0.16, 0.16, 0.34] steel_rim = [0.66, 0.74, 1.0]
        stone_shade = [0.22, 0.20, 0.40] stone_rim = [0.74, 0.70, 1.0]
        pond_rim_color = [0.56, 0.58, 0.72] fountain_color = [0.74, 0.76, 0.90]
        tile_color = [0.74, 0.78, 0.94]
        grass_albedo = [0.46, 0.58, 0.74] grass_shade = [0.20, 0.22, 0.42]
        water_color = [0.08, 0.12, 0.30] reflection_floor = 0.7
    }
}

// Profiles are [radius, height] (R.lathe): a surface faces right of the way
// its profile is walked, so climbing faces out and descending faces in.
let RIM = [[3.2, 0.0], [3.2, 0.35], [3.05, 0.42], [2.9, 0.38], [2.85, 0.0]]
let FOUNTAIN = [
    [0.9, 0.0], [0.85, 0.25], [0.35, 0.35], [0.3, 0.9],                // foot and column
    [1.1, 0.95], [1.15, 1.05], [1.05, 1.1], [0.3, 1.05],               // lower bowl
    [0.22, 1.6], [0.6, 1.65], [0.62, 1.72], [0.55, 1.75], [0.2, 1.72], // upper bowl
    [0.12, 2.1], [0.0, 2.2]                                            // finial
]

// The central platform: 16 x 8 m along x, its top at y = 0. The fountain
// stands in the -x half on a 7 m tiled apron; you start in the +x half facing
// it, on the walkway that runs to the +x end, where the climbing truss leaves.
let CENTER_LENGTH = 16.0
let CENTER_DEPTH = 8.0
let CENTER_THICKNESS = 1.6
let FOUNTAIN_X = -4.0
let APRON_HALF = 3.5
let WALK_HALF = 1.0
let WATER_Y = 0.27
let WATER_RADIUS = 2.9
let PROBE = [FOUNTAIN_X + 1.9, WATER_Y + 1.5, 0.0]
// Roughly the ring of platforms: the box the reflection is projected onto.
// Its -x side is pulled in to the towers' faces (about 12-16 m out), since
// that's what the pond mostly shows from the spawn.
let BOX_MIN = [-15.0, -12.0, -30.0]
let BOX_MAX = [30.0, 20.0, 30.0]

// The ring: platforms RING_RADIUS out, at scattered heights (the first, due
// +x, is the truss's landing, higher than the centre). They are deep enough
// (PLATFORM_DEPTH) that neighbours always overlap vertically. WALKWAY: the
// tiled border's width on their tops.
let RING_COUNT = 6
let RING_RADIUS = 22.0
let PLATFORM_DEPTH = 8.0
let LANDING_TOP = 3.0
let WALKWAY = 1.6
// A truss's half section (truss.mms: rails 0.65 out, 0.13 thick): its centre
// sits this far under the deck it joins, so its top is flush with the deck.
let TRUSS_HALF = 0.72
// Levels of detail for the platforms and trusses, from a sphere of radius
// round the centre: in full near it, as plain boxes (light grey blocks,
// silver trusses) from boxes metres past it, and not at all from nothing.
// Colliders never switch. Equipment nearby should be gone by the boxes.
type PlatformLod = { radius: f32, boxes: f32, nothing: f32 }

export let PLATFORM_LOD: PlatformLod = { radius = 28.0 boxes = 30.0 nothing = 150.0 }
let BLOCK_GREY = [0.70, 0.71, 0.73]
let TRUSS_SILVER = [0.80, 0.82, 0.86]
// Three tall blocks behind the fountain from where you start ([x, z, size,
// top]), reaching from TOWER_BOTTOM well above the ring, so the pond shows
// them in its reflection. Each is joined by a truss to its nearest ring
// platform.
let TOWERS = [[-14.0, -7.0, 5.0, 9.0], [-13.5, 7.5, 4.5, 11.5], [-12.5, 0.0, 3.5, 7.0]]
let TOWER_BOTTOM = -8.0
// The glow along the lit bars of the trusses between the towers' tops, and
// (thinner) along the top face of the lower trusses; its colour is the
// look's glow_color.
let GOLD_RADIUS = 0.54
let TOP_GLOW_RADIUS = 0.18
let TILE_TEXTURE = "assets/textures/pool/white-tiles-surface.png"
let GRASS_TEXTURE = "assets/textures/grass/cartoon-grass-tufts.png"

fn hash01(seed: f32) -> f32 {
    let x = Math.sin(seed * 12.9898 + 78.233) * 43758.5453
    return x - Math.floor(x)
}

fn ring_platforms() -> any {
    let platforms = []
    for i in range(RING_COUNT) {
        let angle = 2.0 * Math.pi * i / RING_COUNT
        let top = -3.0 + 7.0 * hash01(i + 1.0)
        if i == 0 { top = LANDING_TOP }
        platforms.push({
            x = RING_RADIUS * Math.cos(angle) z = -RING_RADIUS * Math.sin(angle)
            size = 7.0 + 3.0 * hash01(i + 11.0) top = top depth = PLATFORM_DEPTH
        })
    }
    return platforms
}

// An upward quad over [x0, x1] x [z0, z1] at height y.
fn top_quad(rect: any, y: f32) -> any {
    let width = rect[1] - rect[0]
    let depth = rect[3] - rect[2]
    return T.position((rect[0] + rect[1]) / 2.0, y, (rect[2] + rect[3]) / 2.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(width, depth, 1.0) {
        R.plane() {}
    }
}

// A box's four sides and bottom, facing out (no top: the top quads are it).
fn body_quads(x: f32, z: f32, width: f32, depth: f32, top: f32, height: f32) -> any {
    let y = top - height / 2.0
    return T {
        T.position(x, y, z + depth / 2.0).scale(width, height, 1.0) { R.plane() {} }
        T.position(x, y, z - depth / 2.0).rotation(0.0, Math.pi, 0.0).scale(width, height, 1.0) { R.plane() {} }
        T.position(x + width / 2.0, y, z).rotation(0.0, Math.pi / 2.0, 0.0).scale(depth, height, 1.0) { R.plane() {} }
        T.position(x - width / 2.0, y, z).rotation(0.0, -Math.pi / 2.0, 0.0).scale(depth, height, 1.0) { R.plane() {} }
        T.position(x, top - height, z).rotation(Math.pi / 2.0, 0.0, 0.0).scale(width, depth, 1.0) { R.plane() {} }
    }
}

fn solid(x: f32, z: f32, width: f32, depth: f32, top: f32, height: f32) -> any {
    return T.position(x, top - height / 2.0, z).scale(width, height, depth) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// A ring platform's top, [x0, x1, z0, z1] rects: a tiled border WALKWAY wide
// (full-length strips front and back, the sides between them) round grass.
fn ring_top(platform: any) -> any {
    let h = platform.size / 2.0
    let x = platform.x
    let z = platform.z
    let w = WALKWAY
    return {
        tiles = [
            [x - h, x + h, z + h - w, z + h], [x - h, x + h, z - h, z - h + w],
            [x - h, x - h + w, z - h + w, z + h - w], [x + h - w, x + h, z - h + w, z + h - w]
        ]
        grass = [[x - h + w, x + h - w, z - h + w, z + h - w]]
    }
}

// The central top: the apron round the fountain and the walkway from it to
// the +x end are tiles; grass fills the rest, edge to edge with them.
fn center_top(length: f32, depth: f32) -> any {
    let hx = length / 2.0
    let hz = depth / 2.0
    let a0 = FOUNTAIN_X - APRON_HALF
    let a1 = FOUNTAIN_X + APRON_HALF
    return {
        tiles = [[a0, a1, -APRON_HALF, APRON_HALF], [a1, hx, -WALK_HALF, WALK_HALF]]
        grass = [
            [-hx, hx, APRON_HALF, hz], [-hx, hx, -hz, -APRON_HALF],
            [-hx, a0, -APRON_HALF, APRON_HALF],
            [a1, hx, WALK_HALF, APRON_HALF], [a1, hx, -APRON_HALF, -WALK_HALF]
        ]
    }
}

// Where the line from a square platform's centre toward (x, z) leaves it.
fn edge_toward(platform: any, x: f32, z: f32) -> vec2 {
    let dx = x - platform.x
    let dz = z - platform.z
    let length = Math.sqrt(dx * dx + dz * dz)
    let ux = dx / length
    let uz = dz / length
    let reach = platform.size / 2.0 / Math.max(Math.abs(ux), Math.abs(uz))
    return [platform.x + ux * reach, platform.z + uz * reach]
}

// Where a truss from a to b ([x, y, z], the ends of its centre line) sits:
// its middle, yaw, then pitch, its length and the whole bays spanning it.
fn truss_frame(a: vec3, b: vec3) -> any {
    let dx = b[0] - a[0]
    let dy = b[1] - a[1]
    let dz = b[2] - a[2]
    let across = Math.sqrt(dx * dx + dz * dz)
    let length = Math.sqrt(across * across + dy * dy)
    let bays = Math.max(1, Math.round(length / truss_span(1)))
    return { mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0]
        yaw = Math.atan2(-dz, dx) pitch = Math.atan2(dy, across) length = length bays = bays }
}

// A truss's collider (kept out of the LOD, so it never switches).
fn truss_solid(a: vec3, b: vec3) -> any {
    let f = truss_frame(a, b)
    return T.position(f.mid[0], f.mid[1], f.mid[2]) {
        name = "fountain_truss_solid"
        T.rotation(0.0, f.yaw, 0.0) {
            T.rotation(0.0, 0.0, f.pitch) {
                Zone.cube([f.length / 2.0, TRUSS_HALF, TRUSS_HALF]) { Collidable.static().friction(0.85) {} }
            }
        }
    }
}

// A truss's bars from a to b, stretched a little so whole bays span it
// exactly (its collider is truss_solid). surface: the bars' material. glow
// (optional, { material color radius faces }) adds an analytic glow along
// every bar of those faces (truss_glow); faces null means the truss's side
// facing light (the look's key light).
type TrussGlow = {
    material: any
    color: vec4
    radius: f32
    faces?: any   // default: the side facing light
}

fn truss_between(a: vec3, b: vec3, surface: any, glow: TrussGlow, light: vec3) -> any {
    let f = truss_frame(a, b)
    let length = f.length
    let bays = f.bays
    let stretch = length / truss_span(bays)
    let yaw = f.yaw
    // The truss's local +Z after the yaw is (sin yaw, 0, cos yaw); the pitch
    // turns about Z, so it doesn't move it.
    let face = "front"
    if light[0] * Math.sin(yaw) + light[2] * Math.cos(yaw) < 0.0 { face = "back" }
    // A plain name for the block below (a member expression there may not
    // attach the component).
    let glow_material = null
    let glow_faces = [face]
    if glow {
        glow_material = glow.material
        if glow.faces { glow_faces = glow.faces }
    }
    return T.position(f.mid[0], f.mid[1], f.mid[2]) {
        name = "fountain_truss"
        T.rotation(0.0, yaw, 0.0) {
            T.rotation(0.0, 0.0, f.pitch) {
                T.scale(stretch, 1.0, 1.0) {
                    truss(bays, false, surface)
                    if glow { T { glow_material truss_glow(bays, glow_faces, glow.radius, glow.color) } }
                }
            }
        }
    }
}

// Deck to deck: from a's top edge facing b to b's top edge facing a, flush
// with both decks.
fn deck_span(a: any, b: any) -> any {
    let from = edge_toward(a, b.x, b.z)
    let to = edge_toward(b, a.x, a.z)
    return { a = [from[0], a.top - TRUSS_HALF, from[1]] b = [to[0], b.top - TRUSS_HALF, to[1]] }
}

fn towers() -> any {
    let out = []
    for tower in TOWERS {
        out.push({ x = tower[0] z = tower[1] size = tower[2] top = tower[3] depth = tower[3] - TOWER_BOTTOM })
    }
    return out
}

// A level truss between two blocks, side to side, halfway up the heights
// they share.
fn level_span(a: any, b: any) -> any {
    let low = Math.max(a.top - a.depth, b.top - b.depth)
    let high = Math.min(a.top, b.top)
    let y = (low + high) / 2.0
    let from = edge_toward(a, b.x, b.z)
    let to = edge_toward(b, a.x, a.z)
    return { a = [from[0], y, from[1]] b = [to[0], y, to[1]] }
}

fn nearest(platforms: any, x: f32, z: f32) -> any {
    let best = null
    let best_distance = 0.0
    for platform in platforms {
        let distance = (platform.x - x) * (platform.x - x) + (platform.z - z) * (platform.z - z)
        if !best || distance < best_distance {
            best = platform
            best_distance = distance
        }
    }
    return best
}

fn platforms_and_trusses(look: FountainLook, radio: any) -> any {
    // Trusses: anime shading with a strong warm rim.
    let steel = Material(anime_surface_definition("middle")).inputs({
        shade_color = look.steel_shade shade_strength = 0.55 shade_threshold = 0.1 lit_threshold = 1.4
        rim_color = look.steel_rim rim_strength = 0.7 rim_power = 2.0
    })
    let dirt = ground_surface("dirt", "middle")
    let ring = ring_platforms()
    let high = towers()
    if radio { ring = radio.ring high = radio.towers }
    let center_size = [CENTER_LENGTH, CENTER_DEPTH, CENTER_THICKNESS]
    if radio && radio["center_size"] { center_size = radio.center_size }
    let center = center_top(center_size[0], center_size[1])
    // The ring and the towers: tiled blocks with walkway-and-grass tops.
    let blocks = []
    for platform in ring { blocks.push(platform) }
    for tower in high { blocks.push(tower) }

    // Shared by every group's meshes (a material's first parent owns it,
    // later ones share it).
    let tile_material = pool_tile_material(null, null, null, 1.0)
    let grass_material = cartoon_grass("middle", { albedo = look.grass_albedo shade_color = look.grass_shade lit_threshold = 1.2 light_tint = 1.0 })
    // Far off: plain boxes, every group's one shared cube mesh (one instanced draw).
    let plain = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.55, 0.58, 0.67] shade_strength = 0.5 shade_threshold = 0.1 lit_threshold = 1.4
        rim_color = [0.9, 0.91, 0.95] rim_strength = 0.08 rim_power = 4.0
    })
    // Each block and truss is a group: one named transform holding its
    // meshes, its far box and its collider, marked with Group {}: a click on
    // any part selects that transform, so the editor moves the group whole.
    // edit_box ([centre, size], local) is the invisible proxy the scene adds
    // while the editor is open (set_group_editing).
    let groups = []
    fn group_lod(radius: f32, detail: any, far: any) -> any {
        // Detail from about the same distance as when the platforms shared
        // one LOD of radius PLATFORM_LOD.radius.
        return LOD.radius(radius) {
            detail
            LOD.level(PLATFORM_LOD.boxes + PLATFORM_LOD.radius - radius) { far }
            LOD.level(PLATFORM_LOD.nothing) {}
        }
    }
    fn tile_mesh(name: str, quads: any, bodies: any) -> any {
        return CombineMesh {
            name = name
            // Lit faces take the sun's gold (light_tint 1).
            tile_material
            C.rgba(look.tile_color[0], look.tile_color[1], look.tile_color[2], 1.0)
            Texture.with_uri(TILE_TEXTURE)
            TextureFiltering.linear()
            for quad in quads { top_quad(quad, quad[4]) }
            for body in bodies { body_quads(0.0, 0.0, body[0], body[1], body[2], body[3]) }
        }
    }
    fn grass_mesh(name: str, quads: any) -> any {
        return CombineMesh {
            name = name
            grass_material
            C.rgba(1.0, 1.0, 1.0, 1.0)
            Texture.with_uri(GRASS_TEXTURE)
            TextureFiltering.linear()
            for quad in quads { top_quad(quad, quad[4]) }
        }
    }
    fn far_box(size: vec2, top: f32, depth: f32) -> any {
        return T.position(0.0, top - depth / 2.0, 0.0).scale(size[0], depth, size[1]) {
            R.cube() { plain C.rgba(BLOCK_GREY[0], BLOCK_GREY[1], BLOCK_GREY[2], 1.0) }
        }
    }
    // A rect [x0, x1, z0, z1] at height y, as [x0, x1, z0, z1, y].
    fn at(rect: vec4, y: f32) -> any { return [rect[0], rect[1], rect[2], rect[3], y] }

    // The central platform, at the origin: tiled apron and walkway, grass,
    // dirt sides.
    let center_tiles = []
    let center_grass = []
    for rect in center.tiles { center_tiles.push(at(rect, 0.0)) }
    for rect in center.grass { center_grass.push(at(rect, 0.0)) }
    let center_radius = Math.sqrt(center_size[0] * center_size[0] + center_size[1] * center_size[1]) / 2.0
    let center_group = T {
        name = "fountain_center"
        Group {}
        group_lod(center_radius, T {
            tile_mesh("fountain_platform_tiles", center_tiles, [])
            grass_mesh("fountain_platform_grass", center_grass)
            CombineMesh {
                name = "fountain_platform_dirt"
                dirt.material
                C.rgba(1.0, 1.0, 1.0, 1.0)
                Texture.with_uri(dirt.uri)
                TextureFiltering.linear()
                body_quads(0.0, 0.0, center_size[0], center_size[1], 0.0, center_size[2])
            }
        }, far_box([center_size[0], center_size[1]], 0.0, center_size[2]))
        solid(0.0, 0.0, center_size[0], center_size[1], 0.0, center_size[2])
    }
    groups.push({ root = center_group edit_box = [[0.0, -center_size[2] / 2.0, 0.0], [center_size[0], center_size[2], center_size[1]]] })

    // The blocks, each at its own centre (its parts in its local space).
    let block_names = []
    for i in range(len(ring)) { block_names.push("fountain_ring_" + i) }
    for i in range(len(high)) { block_names.push("fountain_tower_" + i) }
    let block_groups = []
    for i in range(len(blocks)) {
        let platform = blocks[i]
        if platform["hollow"] { continue }
        let top = ring_top({ x = 0.0 z = 0.0 size = platform.size })
        let tiles = []
        let grass = []
        for rect in top.tiles { tiles.push(at(rect, platform.top)) }
        for rect in top.grass { grass.push(at(rect, platform.top)) }
        let radius = platform.size * 0.71
        let group = T.position(platform.x, 0.0, platform.z) {
            name = block_names[i]
            Group {}
            group_lod(radius, T {
                tile_mesh(block_names[i] + "_tiles", tiles, [[platform.size, platform.size, platform.top, platform.depth]])
                grass_mesh(block_names[i] + "_grass", grass)
            }, far_box([platform.size, platform.size], platform.top, platform.depth))
            solid(0.0, 0.0, platform.size, platform.size, platform.top, platform.depth)
        }
        block_groups.push(group)
        groups.push({ root = group edit_box = [[0.0, platform.top - platform.depth / 2.0, 0.0],
            [platform.size, platform.depth, platform.size]] })
    }

    // Every truss's ends: up from the central platform's +x end onto the
    // landing, then ring neighbours, then each tower to its nearest ring
    // platform.
    // Radio Tower lays its walkways out with its layout (deck surfaces at
    // each end; the truss's centre line is TRUSS_HALF below).
    let landing = ring[0]
    let spans = []
    if radio {
        for walk in radio.walkways {
            spans.push({ a = [walk.a[0], walk.a[1] - TRUSS_HALF, walk.a[2]] b = [walk.b[0], walk.b[1] - TRUSS_HALF, walk.b[2]] })
        }
    } else {
        spans.push({ a = [center_size[0] / 2.0, -TRUSS_HALF, 0.0]
            b = [landing.x - landing.size / 2.0, landing.top - TRUSS_HALF, landing.z] })
        for i in range(RING_COUNT) { spans.push(level_span(ring[i], ring[(i + 1) % RING_COUNT])) }
        for tower in high { spans.push(level_span(tower, nearest(ring, tower.x, tower.z))) }
    }
    // The towers' tops, joined through the middle one: golden in the sun.
    let gold_glow = gaussian_glow_material(1.0)
    let gold = { material = gold_glow color = look.glow_color radius = GOLD_RADIUS faces = null }
    let gold_tops = { material = gold_glow color = look.glow_color radius = TOP_GLOW_RADIUS faces = ["top"] }
    let truss_specs = []
    for span in spans { truss_specs.push({ a = span.a b = span.b glow = gold_tops }) }
    if len(high) >= 3 {
        truss_specs.push({ a = deck_span(high[2], high[0]).a b = deck_span(high[2], high[0]).b glow = gold })
        truss_specs.push({ a = deck_span(high[2], high[1]).a b = deck_span(high[2], high[1]).b glow = gold })
    }
    let truss_groups = []
    for i in range(len(truss_specs)) {
        let spec = truss_specs[i]
        let f = truss_frame(spec.a, spec.b)
        // The truss's parts are built round its middle, then shifted back
        // so the group's origin is that middle.
        let back = [-f.mid[0], -f.mid[1], -f.mid[2]]
        let group = T.position(f.mid[0], f.mid[1], f.mid[2]) {
            name = "fountain_truss_" + i
            Group {}
            T.position(back[0], back[1], back[2]) {
                group_lod(f.length / 2.0, truss_between(spec.a, spec.b, steel, spec.glow, look.light), T {
                    T.position(f.mid[0], f.mid[1], f.mid[2]).rotation(0.0, f.yaw, 0.0) {
                        T.rotation(0.0, 0.0, f.pitch).scale(f.length, 2.0 * TRUSS_HALF, 2.0 * TRUSS_HALF) {
                            R.cube() { plain C.rgba(TRUSS_SILVER[0], TRUSS_SILVER[1], TRUSS_SILVER[2], 1.0) }
                        }
                    }
                })
                truss_solid(spec.a, spec.b)
            }
        }
        truss_groups.push(group)
        // The proxy box is turned with the truss (yaw, then pitch).
        groups.push({ root = group edit_box = [[0.0, 0.0, 0.0], [f.length, 2.0 * TRUSS_HALF, 2.0 * TRUSS_HALF]]
            yaw = f.yaw pitch = f.pitch })
    }

    let root = T {
        name = "fountain_platforms"
        Raycastable.disabled()
        center_group
        for group in block_groups { group }
        for group in truss_groups { group }
        if radio {
            let tile = pool_tile_material(null, null, null, 1.0)
            let concrete = Material(anime_surface_definition("middle")).inputs({
                shade_color = [0.55, 0.58, 0.67] shade_strength = 0.55 shade_threshold = 0.1 lit_threshold = 1.4
                rim_color = [0.9, 0.91, 0.95] rim_strength = 0.08 rim_power = 4.0
            })
            radio_tower_passage(landing, radio.passage_floor, tile, concrete, steel, radio.viewer)
        }
    }
    return { root = root groups = groups }
}

// A flat profile walked in toward the centre (faces up), in rings, so the
// wave_grid vertex stage has vertices to move.
fn disc(radius: f32, rings: f32) -> any {
    let profile = []
    for i in range(rings + 1) { profile.push([radius * (1.0 - i / rings), 0.0]) }
    return profile
}

// The pond's rim as a ring of invisible blocks, so you walk round the water
// instead of into it.
fn rim_block(radius: f32, angle: f32, width: f32) -> any {
    return T.position(radius * Math.sin(angle), 0.5, radius * Math.cos(angle)).rotation(0.0, angle, 0.0).scale(width, 1.0, 0.4) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

fn rim_collider(radius: f32, count: f32) -> any {
    let width = 2.0 * Math.pi * radius / count * 1.15
    return T {
        name = "pond_rim_collider"
        for i in range(count) { rim_block(radius, 2.0 * Math.pi * i / count, width) }
    }
}

fn reflected_water(look: FountainLook, water: any) -> any {
    // Five faces: seen from above, the water never reflects downward.
    let probe = CubeCamera.size(256).faces("+x -x +y +z -z").near(0.05).far(100.0).exclude(water)

    // wave_grid's vertex stage reads the block's first three fields.
    let definition = MaterialDefinition(MaterialBase.wave_grid()).fragment("assets/shaders/pond-water.frag").inputs({
        time_seconds: f32, big_height: f32, big_length: f32,
        ripple_height: f32, ripple_length: f32, reflection_strength: f32, reflection_floor: f32,
        water_color: vec3, probe_position: vec3, box_min: vec3, box_max: vec3,
        environment: cube
    })
    let water_material = Material(definition).inputs({
        // Long, slow swells (four times the wavelength they had), twice the
        // height, so the surface rolls gently and the reflection holds together.
        time_seconds = 0.0 big_height = 0.024 big_length = 5.2
        ripple_height = 0.006 ripple_length = 1.4
        // Reflective from any angle (0.55 looking straight down, rising to
        // full at grazing), over the look's pool floor colour.
        reflection_strength = 1.0 reflection_floor = look.reflection_floor
        water_color = look.water_color
        probe_position = PROBE box_min = BOX_MIN box_max = BOX_MAX
        environment = probe
    })
    let state = { time = 0.0 baked = false }
    on_global("FrameTick", fn(event) {
        state.time = state.time + event.dt_sec
        water_material.set_input("time_seconds", state.time)
        if !state.baked && state.time > 0.5 {
            state.baked = true
            probe.bake()
        }
    })
    on(probe, "CaptureReady", fn(event) { print("[fountain] cube baked") })
    return { material = water_material probe = probe }
}

// The platforms, trusses, towers, fountain and pond. Pass a water material
// to use the pond mesh without its default reflection capture. Returns
// { root, probe, groups }; probe is null when a water material was
// supplied; groups are the platforms' and trusses' editable groups
// ({ root, edit_box, yaw?, pitch? }, see set_group_editing).
export fn fountain_pond(look: FountainLook, radio: any, water_material: any) -> any {
    if !look { look = fountain_dawn_look([0.7, 0.24, -0.7]) }
    // In the basin group, which stands at FOUNTAIN_X.
    let water = T.position(0.0, WATER_Y, 0.0) { name = "pond_water" }
    let probe = null
    if !water_material {
        let reflected = reflected_water(look, water)
        probe = reflected.probe
        water_material = reflected.material
    }
    let stone = Material(anime_surface_definition("middle")).inputs({
        shade_color = look.stone_shade shade_strength = 0.6 shade_threshold = 0.0 lit_threshold = 1.2
        rim_color = look.stone_rim rim_strength = 0.25 rim_power = 3.0
    })
    // Bound with let before attach (an inline node isn't built until bound).
    let surface = R.lathe(disc(WATER_RADIUS, 24), 64) { water_material C.rgba(1.0, 1.0, 1.0, 1.0) }
    water.attach(surface)

    let platforms = platforms_and_trusses(look, radio)
    // The rim, fountain and water: one editable group.
    let basin = T.position(FOUNTAIN_X, 0.0, 0.0) {
        name = "fountain_pond_basin"
        Group {}
        rim_collider(3.1, 24)
        R.lathe(RIM, 64) { stone C.rgba(look.pond_rim_color[0], look.pond_rim_color[1], look.pond_rim_color[2], 1.0) }
        if !radio || !radio.omit_fountain {
            R.lathe(FOUNTAIN, 48) { stone C.rgba(look.fountain_color[0], look.fountain_color[1], look.fountain_color[2], 1.0) }
        }
        water
    }
    platforms.groups.push({ root = basin edit_box = [[0.0, 0.25, 0.0], [6.4, 0.5, 6.4]] })
    let root = T {
        name = "fountain_pond"
        platforms.root
        basin
        if probe { T.position(PROBE[0], PROBE[1], PROBE[2]) { probe } }
    }

    return { root = root probe = probe groups = platforms.groups }
}


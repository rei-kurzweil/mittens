import { f32 } from "types"
import { SUBWAY_SECTION } from "../subway_station_platform.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { cartoon_grass } from "../materials/cartoon_grass.mms"
import { platform_concrete_surface } from "../materials/subway_platform_surfaces.mms"
import { sakura_tree_custom } from "../plants/sakura_tree.mms"
import { electric_track_lod, PLATE_COLOR, RAIL_COLOR } from "../trains/electric_track.mms"
import { lilac_night_sky } from "../backgrounds/lilac_night_sky.mms"
import { kawaii_stars_glow } from "../backgrounds/kawaii_stars_glow.mms"
import { gaussian_clouds } from "../backgrounds/gaussian_clouds.mms"

let BANK_SPAN = 20.0
let BANK_HEIGHT = 5.0
let PROFILE = [[0.0, 0.0], [2.2, 0.65], [15.5, 4.75], [BANK_SPAN, BANK_HEIGHT]]
let BLOSSOMS = "assets/textures/cherry-blossoms/sakura-blossom-256.png"

// A bank segment is only the visible grass surface. Thin slabs under its
// faces preserve the same smooth walkable profile from bottom to crest.
fn bank_piece(side: f32, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, span: f32, solid: bool) -> any {
    let dx = x1 - x0
    let dy = y1 - y0
    let width = Math.sqrt(dx * dx + dy * dy)
    let angle = side * Math.atan2(dy, dx)
    let x = side * (x0 + x1) / 2.0
    let y = (y0 + y1) / 2.0
    if solid {
        return T.position(x + 0.10 * Math.sin(angle), y - 0.10 * Math.cos(angle), z).rotation(0.0, 0.0, angle) {
            Zone.cube([width / 2.0, 0.10, span / 2.0]) { Collidable.static().friction(0.85) {} }
        }
    }
    return T.position(x, y, z).rotation(0.0, 0.0, angle) {
        T.rotation(-Math.pi / 2.0, 0.0, 0.0).scale(width, span, 1.0) { R.plane() {} }
    }
}

fn blossom_only(material: any) -> any {
    return CombineMesh {
        material
        Texture.with_uri(BLOSSOMS)
        TextureFiltering.linear()
        for i in range(5) {
            let a = i * 2.4
            T.position(0.9 * Math.cos(a), 1.55 + 0.24 * i, 0.72 * Math.sin(a))
                .rotation(0.25, a, a * 0.1).scale(1.15, 1.15, 1.0) {
                R.square() { C.rgba(1.0, 0.75, 0.83, 1.0) }
            }
        }
    }
}

// Skyline shells have a front, returns and roof only. The hill covers the
// bottom and only the track-facing facade needs windows.
fn low_rise(depth: f32, width: f32, height: f32, color: vec3) -> any {
    return T {
        T.position(0.0, height / 2.0, 0.0).scale(width, height, 1.0) {
            R.plane() { C.rgba(color[0], color[1], color[2], 1.0) }
        }
        T.position(0.0, height, -depth / 2.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(width, depth, 1.0) {
            R.plane() { C.rgba(0.23, 0.24, 0.30, 1.0) }
        }
        for side in [-1.0, 1.0] {
            T.position(side * width / 2.0, height / 2.0, -depth / 2.0)
                .rotation(0.0, side * Math.pi / 2.0, 0.0).scale(depth, height, 1.0) {
                R.plane() { C.rgba(color[0] * 0.69, color[1] * 0.69, color[2] * 0.69, 1.0) }
            }
        }
        for story in range(2) {
            for bay in range(5) {
                let warm = 0.26
                if (bay + story) % 3 == 0 { warm = 0.66 }
                T.position((bay - 2.0) * width / 6.0, (story + 0.55) * height / 2.0, 0.015)
                    .scale(0.90, 0.85, 1.0) {
                    R.plane() { C.rgba(warm, warm * 0.82, warm * 0.69, 1.0) }
                }
            }
        }
    }
}

export fn davisville_trench(name: str, length: f32) -> any {
    let s = SUBWAY_SECTION
    let concrete = platform_concrete_surface("middle", 3.0)
    let grass = cartoon_grass("middle", { albedo = [0.35, 0.57, 0.33], density = 0.52 })
    let building_material = anime_surface()
    let blossom_definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/sakura-blossom.frag")
        .inputs({ brightness: f32 })
    let blossom_material = Material(blossom_definition).inputs({ brightness = 0.72 })
    let rail = anime_surface()
    let width = s.trackway_half
    let floor = s.slab_top
    let crest = floor + BANK_HEIGHT
    let part = length / 3.0
    let sky = T {
        name = name + "_night_sky"
        lilac_night_sky({ moon_direction = [-0.80, 0.49, -0.32] })
        T.position(0.0, 0.0, length / 2.0) {
            kawaii_stars_glow({ count = 145.0 radius = 66.0 lowest = 0.18 size = [0.08, 0.23] twinkle = 0.0
                colors = [[0.87, 0.91, 1.0], [0.97, 0.93, 0.84]] }).root
            gaussian_clouds([[-43.0, 19.0, -24.0, 18.0], [35.0, 23.0, -36.0, 22.0], [30.0, 20.0, 34.0, 16.0]],
                { tint = [0.33, 0.39, 0.55] opacity = 0.43 splats_per_bank = 22.0 })
        }
    }
    let root = T {
        name = name
        sky
        CombineMesh {
            name = name + "_bed_and_portal_surrounds"
            concrete.material
            Texture.with_uri(concrete.uri)
            T.position(0.0, floor - 0.20, length / 2.0).scale(2.0 * width, 0.40, length) {
                R.cube() { C.rgba(0.115, 0.075, 0.068, 1.0) }
            }
            // Concrete lintels frame the rectangular openings into the
            // Davisville and Eglinton cut-and-cover sections.
            for z in [0.16, length - 0.16] {
                let h = crest + 0.55 - s.tunnel_ceiling
                T.position(0.0, s.tunnel_ceiling + h / 2.0, z).scale(2.0 * width + 0.7, h, 0.32) {
                    R.cube() { C.rgba(0.34, 0.32, 0.31, 1.0) }
                }
            }
        }
        T.position(0.0, floor - 0.20, length / 2.0) {
            Zone.cube([width, 0.20, length / 2.0]) { Collidable.static().friction(0.85) {} }
        }
        for i in range(3) {
            let z = (i + 0.5) * part
            T {
                name = name + "_banks_" + i
                CombineMesh {
                    grass
                    Texture.with_uri("assets/textures/grass/cartoon-grass-tufts.png")
                    TextureFiltering.linear()
                    for side in [-1.0, 1.0] {
                        for j in range(3) {
                            bank_piece(side, width + PROFILE[j][0], floor + PROFILE[j][1],
                                width + PROFILE[j + 1][0], floor + PROFILE[j + 1][1], z, part, false)
                        }
                    }
                }
                for side in [-1.0, 1.0] {
                    for j in range(3) {
                        bank_piece(side, width + PROFILE[j][0], floor + PROFILE[j][1],
                            width + PROFILE[j + 1][0], floor + PROFILE[j + 1][1], z, part, true)
                    }
                }
            }
            for side in [-1.0, 1.0] {
                let size = 1.05 + i * 0.14
                T.position(side * (width + BANK_SPAN - 1.5), crest - 0.083, z + side * 3.0) {
                    LOD.radius(2.4) {
                        sakura_tree_custom(2, size, 0.19, building_material, blossom_material)
                        LOD.level(34.0) { blossom_only(blossom_material) }
                        LOD.level(70.0) {}
                    }
                }
            }
            CombineMesh {
                building_material
                let side = 1.0
                if i == 1 { side = -1.0 }
                T.position(side * (width + BANK_SPAN + 2.0), crest - 0.30, z - 2.0)
                    .rotation(0.0, -side * Math.pi / 2.0, 0.0) {
                    low_rise(4.0, 8.0, 5.4 + i * 0.30, [0.40, 0.41, 0.46])
                }
                if i != 1 {
                    T.position(side * (width + BANK_SPAN + 3.0), crest - 0.30, z + 5.4)
                        .rotation(0.0, -side * Math.pi / 2.0, 0.0) {
                        low_rise(4.5, 5.5, 4.7, [0.45, 0.39, 0.39])
                    }
                }
            }
        }
        for side in [-1.0, 1.0] {
            T.position(side * s.track_x, 0.0, length / 2.0) {
                electric_track_lod(name + "_track_" + side, length, s.gauge, 0.7, s.rail_y, PLATE_COLOR, RAIL_COLOR, rail)
            }
        }
    }
    return { root = root sky = sky region = [[0.0, 9.0, length / 2.0], [width + BANK_SPAN + 8.0, 12.0, length / 2.0]] }
}

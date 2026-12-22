import { f32, vec3 } from "types"

// The subway station platform's surfaces (subway_station_platform.mms),
// each its own material, so they're tuned here without touching the pool
// tiles or the ground surfaces whose shaders they draw with. All are laid
// by world position (UVs don't matter); each returns { material, uri }:
// give the box the material, Texture.with_uri(uri) and a colour (or pass
// both to Geometry.box_shell as a surface).
//
//   platform_floor_surface: 75 cm floor tiles with soft noise, flat
//     (anime-triplanar.frag, assets/textures/ground/floor-tiles.png).
//   tactile_strip_surface: the edge strip's raised domes, normal mapped so
//     lights catch their rims (pool-tiles.frag's packed normal + albedo,
//     assets/textures/ground/tactile-dots-surface.png).
//   platform_wall_surface: white wall tiles (the pool tiles' texture and
//     shader, its own matte-ish settings).
//   platform_brick_wall_surface: the same white tiles laid 2 x 1, every
//     other row offset (assets/textures/pool/white-brick-tiles-surface.png,
//     four offset rows per texture repeat).
//   platform_concrete_surface: plain concrete, for the ceiling (warm
//     off-white) and the trackway (dark grey); tile_size sets the grain.

// The tactile texture's dome spacing in metres (4 x 4 domes per tile): the
// domes' centres sit at (k + 0.5) * TACTILE_DOME_PITCH in world X and Z.
export let TACTILE_DOME_PITCH: f32 = 0.06
export let PLATFORM_TILE_WIDTH: f32 = 0.75

let triplanar = { near = null middle = null far = null }
fn triplanar_definition(bucket: str) -> any {
    if triplanar[bucket] == null {
        triplanar[bucket] = MaterialDefinition(MaterialBase()).opaque_bucket(bucket)
            .fragment("assets/shaders/anime-triplanar.frag")
            .inputs({
                shade_color: vec3
                shade_strength: f32
                shade_threshold: f32
                lit_threshold: f32
                rim_color: vec3
                rim_strength: f32
                rim_power: f32
                tile_size: f32
                texture_strength: f32
            })
    }
    return triplanar[bucket]
}

let packed = { near = null middle = null far = null }
fn packed_definition(bucket: str) -> any {
    if packed[bucket] == null {
        packed[bucket] = MaterialDefinition(MaterialBase()).opaque_bucket(bucket)
            .fragment("assets/shaders/pool-tiles.frag")
            .inputs({
                tile_size: f32
                normal_strength: f32
                specular_strength: f32
                shininess: f32
                rim_strength: f32
                shade_threshold: f32
                lit_threshold: f32
                ambient_strength: f32
                shade_floor: f32
                light_tint: f32
                vertex_ao: f32
            })
    }
    return packed[bucket]
}

fn flat_surface(bucket: str, uri: str, tile_size: f32, texture_strength: f32, shade_color: vec3) -> any {
    let material = Material(triplanar_definition(bucket)).inputs({
        shade_color = shade_color
        shade_strength = 0.5
        shade_threshold = 0.1
        lit_threshold = 1.4
        rim_color = [1.0, 1.0, 1.0]
        rim_strength = 0.0
        rim_power = 4.0
        tile_size = tile_size
        texture_strength = texture_strength
    })
    return { material = material uri = uri }
}

export fn platform_floor_surface(bucket: str) -> any {
    if bucket == null { bucket = "middle" }
    return flat_surface(bucket, "assets/textures/ground/floor-tiles.png", 3.0 * PLATFORM_TILE_WIDTH, 1.0, [0.52, 0.50, 0.56])
}

export fn platform_concrete_surface(bucket: str, tile_size: f32) -> any {
    if bucket == null { bucket = "middle" }
    if tile_size == null { tile_size = 3.0 }
    return flat_surface(bucket, "assets/textures/ground/concrete.png", tile_size, 0.6, [0.50, 0.48, 0.52])
}

export fn tactile_strip_surface(bucket: str) -> any {
    if bucket == null { bucket = "middle" }
    let material = Material(packed_definition(bucket)).inputs({
        // The texture holds 4 x 4 domes.
        tile_size = TACTILE_DOME_PITCH * 4.0
        normal_strength = 1.0
        specular_strength = 0.35
        shininess = 24.0
        rim_strength = 0.1
        shade_threshold = 0.05
        lit_threshold = 2.0
        ambient_strength = 0.0
        shade_floor = 0.55
        light_tint = 0.0
        vertex_ao = 0.0
    })
    return { material = material uri = "assets/textures/ground/tactile-dots-surface.png" }
}

export fn platform_brick_wall_surface(bucket: str, wall_height: f32) -> any {
    // Four rows repeat in the image. Fit seven courses to the wall.
    return wall_tiles(bucket, wall_height * 4.0 / 7.0, "assets/textures/pool/white-brick-tiles-surface.png")
}

export fn platform_wall_surface(bucket: str) -> any {
    return wall_tiles(bucket, 0.25, "assets/textures/pool/white-tiles-surface.png")
}

fn wall_tiles(bucket: str, tile_size: f32, uri: str) -> any {
    if bucket == null { bucket = "middle" }
    let material = Material(packed_definition(bucket)).inputs({
        tile_size = tile_size
        normal_strength = 1.0
        specular_strength = 0.5
        shininess = 48.0
        rim_strength = 0.15
        shade_threshold = 0.05
        lit_threshold = 2.0
        ambient_strength = 0.0
        shade_floor = 0.5
        light_tint = 0.0
        vertex_ao = 0.0
    })
    return { material = material uri = uri }
}

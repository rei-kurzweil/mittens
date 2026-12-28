import { f32, vec3 } from "types"

// World-placed textured surfaces (assets/shaders/anime-triplanar.frag): the
// anime surface's lighting with a seamless texture laid by world position,
// tile metres across, so a box of any size keeps the texture's scale on
// every face. Textures and their generators: assets/textures/ground/README.md.
//
// ground_surface(kind, bucket) returns { material, uri }; kind is "dirt",
// "gravel", "concrete", "road" (faint concrete, for a painted deck),
// "siding" (clapboards), "shingles" (roof tabs), "cobblestone" (paving), or
// "rock" (cracked cliff slabs). surface_box(position, size, color, surface, collide)
// is a box wearing it (collide adds a static collider).

let shared = { near = null middle = null far = null }
fn definition(bucket: str) -> any {
    if shared[bucket] == null {
        shared[bucket] = MaterialDefinition(MaterialBase()).opaque_bucket(bucket)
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
    return shared[bucket]
}

let KINDS = {
    dirt = { uri = "assets/textures/ground/dirt-layers.png" tile_size = 7.0 texture_strength = 1.0
        shade_color = [0.42, 0.34, 0.40] }
    gravel = { uri = "assets/textures/ground/gravel.png" tile_size = 1.1 texture_strength = 0.85
        shade_color = [0.40, 0.42, 0.50] }
    cobblestone = { uri = "assets/textures/ground/cobblestone.png" tile_size = 2.8 texture_strength = 1.0
        shade_color = [0.49, 0.45, 0.56] }
    concrete = { uri = "assets/textures/ground/concrete.png" tile_size = 3.0 texture_strength = 0.8
        shade_color = [0.48, 0.50, 0.58] }
    // Concrete paving under a painted colour: the concrete's grain, faint.
    road = { uri = "assets/textures/ground/concrete.png" tile_size = 4.0 texture_strength = 0.4
        shade_color = [0.48, 0.50, 0.58] }
    siding = { uri = "assets/textures/ground/siding.png" tile_size = 1.6 texture_strength = 0.9
        shade_color = [0.50, 0.50, 0.58] }
    shingles = { uri = "assets/textures/ground/shingles.png" tile_size = 2.0 texture_strength = 0.9
        shade_color = [0.42, 0.40, 0.48] }
    rock = { uri = "assets/textures/ground/rock.png" tile_size = 6.0 texture_strength = 0.85
        shade_color = [0.40, 0.38, 0.46] }
}

export fn ground_surface(kind: str, bucket: str) -> any {
    if bucket == null { bucket = "middle" }
    let settings = KINDS[kind]
    let material = Material(definition(bucket)).inputs({
        shade_color = settings.shade_color
        shade_strength = 0.55
        shade_threshold = 0.1
        lit_threshold = 1.4
        rim_color = [1.0, 1.0, 1.0]
        rim_strength = 0.0
        rim_power = 4.0
        tile_size = settings.tile_size
        texture_strength = settings.texture_strength
    })
    return { material = material uri = settings.uri }
}

export fn surface_box(position: vec3, size: vec3, color: any, surface: any, collide: bool) -> any {
    let box = T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() {
            surface.material
            C.rgba(color[0], color[1], color[2], 1.0)
            Texture.with_uri(surface.uri)
            TextureFiltering.linear()
        }
    }
    if collide {
        let zone = Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        box.attach(zone)
    }
    return box
}

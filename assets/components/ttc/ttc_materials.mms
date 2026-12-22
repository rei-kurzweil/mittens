import { f32, vec3 } from "types"
import { anime_surface_in } from "../materials/anime_surface.mms"
import { keep_shared } from "../materials/glow_splat.mms"

// Materials for the TTC train parts (seat.mms, car_floor.mms, the car's
// shell). Each is made once and shared (keep_shared), so every seat, floor
// and car batches together. All draw in the near opaque bucket, before the
// stations and tunnels (middle): riding, the car's inside writes depth
// first and the scenery behind its walls is rejected early.
//   velvet(): red seat velvet, worn dusty pink in the middle of each face, with a
//     grazing sheen (assets/shaders/ttc-velvet.frag). Colour it with C.rgba.
//     velvet_runner(): the same, unworn (the floor's velvet line).
//   chrome(): the pool ladder's shiny matcap chrome, for seat bezels and
//     poles; returns { material, uri } (give the uri as the Texture).
//   brushed_metal(): the car's outside, anime-shaded with fine streaks;
//     { material, uri }, laid by UV (generate_brushed_metal_texture.py).
//   grip_floor(): the car floor's grippy sheet; { material, uri }, laid by
//     UV (generate_grip_floor_texture.py).
export let VELVET_RED: vec3 = [0.55, 0.06, 0.08]
export let GRIP_GREY: vec3 = [0.30, 0.30, 0.32]

let velvet_definition = MaterialDefinition(MaterialBase()).opaque_bucket("near")
    .fragment("assets/shaders/ttc-velvet.frag")
    .inputs({
        shade_color: vec3
        shade_strength: f32
        shade_threshold: f32
        lit_threshold: f32
        sheen_color: vec3
        sheen_strength: f32
        sheen_power: f32
        wear_strength: f32
        wear_radius: f32
    })

// The pool ladder's chrome (matcap_metal.mms), in the near bucket.
let chrome_definition = MaterialDefinition(MaterialBase()).opaque_bucket("near")
    .fragment("assets/shaders/pool-metal-matcap.frag").inputs({ brightness: f32 })

let shared = { velvet = null runner = null chrome = null brushed = null grip = null }

fn velvet_material(wear: f32) -> any {
    return keep_shared(Material(velvet_definition).inputs({
            shade_color = [0.45, 0.30, 0.40]
            shade_strength = 0.55
            shade_threshold = 0.1
            lit_threshold = 1.2
            sheen_color = [1.0, 0.85, 0.85]
            sheen_strength = 0.55
            sheen_power = 2.5
            wear_strength = wear
            wear_radius = 0.42
        }))
}

export fn velvet() -> any {
    if !shared.velvet { shared.velvet = velvet_material(0.65) }
    return shared.velvet
}

// The same velvet without the worn middle: the floor's velvet line.
export fn velvet_runner() -> any {
    if !shared.runner { shared.runner = velvet_material(0.0) }
    return shared.runner
}

export fn chrome() -> any {
    if !shared.chrome {
        shared.chrome = { material = keep_shared(Material(chrome_definition).inputs({ brightness = 0.95 })) uri = "assets/textures/pool/chrome-matcap.png" }
    }
    return shared.chrome
}

export fn brushed_metal() -> any {
    if !shared.brushed {
        shared.brushed = { material = keep_shared(anime_surface_in("near")) uri = "assets/textures/ttc/brushed-metal.png" }
    }
    return shared.brushed
}

export fn grip_floor() -> any {
    if !shared.grip {
        shared.grip = { material = keep_shared(anime_surface_in("near")) uri = "assets/textures/ttc/grip-floor.png" }
    }
    return shared.grip
}

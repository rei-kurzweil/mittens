import { f32, str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"
import { ground_surface, surface_box } from "../materials/ground_surfaces.mms"
import { gable_roof } from "../buildings/house_parts.mms"
import { ammo_restock_slot } from "../weapons/weapon_restock.mms"
import { sta_rocket_ammo } from "../projectiles/sta_rocket_ammo.mms"
import { ROCKET_RESTOCK_SECONDS } from "../sta_ammo_cabinet.mms"
import { bullet_magazine } from "../weapons/bullet_magazine.mms"
import { plasma_rifle } from "../weapons/plasma_rifle.mms"
import { plasma_rifle_ammo } from "../weapons/plasma_rifle_ammo.mms"
import { ship_machine_pistol } from "../weapons/ship_machine_pistol.mms"
import { shared_sta_launcher } from "../weapons/shared_sta_launcher.mms"
import { ship_input_controller } from "../ship_input_controller.mms"

let solid = anime_surface()
let siding = ground_surface("siding", "middle")
let shingles = ground_surface("shingles", "middle")
let CREAM = [1.0, 0.89, 0.73]
let BERRY = [0.58, 0.19, 0.36]

fn box(at: vec3, size: vec3, tint: vec3, collide: bool) -> any {
    return T.position(at[0], at[1], at[2]).scale(size[0], size[1], size[2]) {
        R.cube() { solid C.rgba(tint[0], tint[1], tint[2], 1.0) }
        if collide { Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} } }
    }
}

fn window(x: f32, y: f32, z: f32) -> any {
    return T.position(x, y, z) {
        box([0.0, 0.0, 0.0], [0.80, 1.13, 0.095], CREAM, false)
        box([0.0, 0.02, 0.055], [0.64, 0.93, 0.035], [0.24, 0.62, 0.75], false)
        box([0.0, 0.02, 0.085], [0.046, 0.94, 0.025], CREAM, false)
        box([0.0, 0.04, 0.085], [0.64, 0.046, 0.025], CREAM, false)
        box([0.0, -0.55, 0.082], [0.92, 0.12, 0.22], BERRY, false)
    }
}

export fn equestria_house(name: str, at: vec3, yaw: f32, height: f32, tint: vec3, roof_tint: vec3) -> any {
    let width = 3.65
    let depth = 3.55
    let face = depth / 2.0 + 0.015
    return T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0) {
        name = name
        surface_box([0.0, height / 2.0, 0.0], [width, height, depth], tint, siding, true)
        gable_roof(name + "_roof", width, depth, height, 1.43, 0.30, roof_tint, shingles.material, shingles.uri)
        box([0.0, 0.13, 0.0], [width + 0.10, 0.26, depth + 0.10], CREAM, false)
        box([0.0, height - 0.14, face], [width + 0.10, 0.19, 0.14], CREAM, false)
        for side in [-1.0, 1.0] {
            box([side * (width / 2.0 - 0.10), height / 2.0, face], [0.14, height, 0.12], CREAM, false)
            window(side * 0.86, height - 1.25, face)
        }
        window(-1.12, 1.59, face)
        box([0.35, 1.08, face], [1.19, 2.13, 0.10], CREAM, false)
        box([0.35, 1.03, face + 0.062], [0.98, 2.04, 0.073], BERRY, false)
        T.position(0.66, 1.02, face + 0.12).scale(0.09, 0.09, 0.09) {
            R.sphere() { solid C.rgba(0.91, 0.66, 0.28, 1.0) }
        }
    }
}

fn thatched_roof(width: f32, depth: f32, base: f32, sun: vec3) -> any {
    let rise = 1.52
    let slope = Math.atan2(rise, depth / 2.0)
    let run = depth / 2.0 + 0.53
    let drop = run * Math.tan(slope)
    let ridge = base + rise + 0.18
    let roof_length = Math.sqrt(run * run + drop * drop)
    let mat = Material(MaterialDefinition(MaterialBase()).fragment("assets/shaders/equestria-thatch.frag")
        .inputs({ sun_direction: vec3, repeats: f32 })).inputs({ sun_direction = sun, repeats = 6.0 })
    return T {
        gable_roof("equestria_hut_roof_deck", width, depth, base, rise, 0.16,
            [0.59, 0.37, 0.14], solid, null)
        for yaw in [0.0, Math.pi] {
            T.rotation(0.0, yaw, 0.0) {
                T.position(0.0, ridge - drop / 2.0, run / 2.0)
                    .rotation(-slope, 0.0, 0.0).scale(width + 0.77, roof_length, 1.0) {
                    R.plane() {
                        mat
                        Texture.with_uri("assets/textures/ground/thatch.png")
                        TextureFiltering.linear()
                    }
                }
            }
        }
    }
}

fn crate(name: str, width: f32, tint: vec3) -> any {
    let brace = [0.70, 0.45, 0.21]
    return T {
        name = name
        box([0.0, 0.26, 0.0], [width, 0.52, 0.83], tint, true)
        for side in [-1.0, 1.0] {
            box([side * (width / 2.0 - 0.11), 0.28, 0.43], [0.11, 0.54, 0.05], brace, false)
            box([side * (width / 2.0 - 0.03), 0.57, 0.0], [0.06, 0.12, 0.83], tint, false)
            box([0.0, 0.57, side * 0.39], [width - 0.12, 0.12, 0.055], tint, false)
            box([0.0, 0.27 + side * 0.19, 0.431], [width - 0.08, 0.028, 0.042], brace, false)
        }
    }
}

fn weapon_options(id: str) -> any {
    return { weapon_id = id left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer"
        user = "#local_avatar" opaque_bucket = "near" }
}

export fn equestria_supply_hut(at: vec3, yaw: f32, sun: vec3) -> any {
    let wall = [0.95, 0.57, 0.62]
    let pistol = ship_machine_pistol("equestria_pistol", weapon_options("equestria.pistol"))
    let rifle = plasma_rifle("equestria_plasma_rifle", weapon_options("equestria.plasma"))
    let launcher = shared_sta_launcher("equestria_rocket_launcher", weapon_options("equestria.sta"))
    let input = ship_input_controller(false, [rifle.grip, launcher.grip], [pistol])
    let height = 2.95
    let width = 6.4
    let depth = 4.2
    return T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0) {
        name = "equestria_supply_hut"
        input
        surface_box([0.0, height / 2.0, -2.00], [width, height, 0.20], wall, siding, true)
        for side in [-1.0, 1.0] {
            surface_box([side * 3.10, height / 2.0, 0.0], [0.20, height, depth], wall, siding, true)
            box([side * 2.82, height / 2.0, 2.00], [0.22, height, 0.22], CREAM, true)
        }
        box([0.0, height - 0.23, 2.0], [width, 0.40, 0.20], wall, true)
        box([0.0, -0.058, 0.0], [width, 0.15, depth], [0.66, 0.41, 0.26], false)
        thatched_roof(width, depth, height, sun)
        T.position(-0.85, 2.64, 2.116).scale(0.23, 0.23, 0.23) {
            Text { "Town Supplies" C.rgba(0.36, 0.12, 0.23, 1.0) }
        }
        T.position(-1.82, 0.02, -1.15) {
            crate("equestria_weapon_crate", 1.45, [0.48, 0.30, 0.30])
            T.position(-0.41, 0.60, 0.0) { pistol }
            T.position(0.27, 0.60, -0.05) { rifle.root }
            T.position(-0.33, 0.53, 0.27) {
                ammo_restock_slot("equestria_magazine", 45.0, 2.0, bullet_magazine)
            }
            T.position(0.29, 0.53, 0.27) {
                ammo_restock_slot("equestria_plasma_cell", 45.0, 2.0, plasma_rifle_ammo)
            }
        }
        T.position(0.0, 0.02, -1.15) {
            crate("equestria_launcher_crate", 1.30, [0.48, 0.30, 0.30])
            T.position(0.0, 0.60, 0.0) { launcher.root }
        }
        T.position(1.76, 0.02, -1.15) {
            crate("equestria_rocket_crate", 1.40, [0.40, 0.38, 0.24])
            for row in range(2) {
                for col in range(4) {
                    T.position((col - 1.5) * 0.28, 0.53, (row - 0.5) * 0.39) {
                        ammo_restock_slot("equestria_round_" + row + "_" + col, ROCKET_RESTOCK_SECONDS, 2.0,
                            fn(name: str) -> any { return sta_rocket_ammo(name, row == 1) })
                    }
                }
            }
        }
    }
}

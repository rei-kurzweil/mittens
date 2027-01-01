import { f32, str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"
import { weapon_crate, CRATE_DECK } from "../props/weapon_crate.mms"
import { moving_restock_slot } from "../weapons/weapon_restock.mms"
import { bullet_magazine } from "../weapons/bullet_magazine.mms"
import { plasma_rifle_ammo } from "../weapons/plasma_rifle_ammo.mms"
import { plasma_rifle } from "../weapons/plasma_rifle.mms"
import { ship_machine_pistol } from "../weapons/ship_machine_pistol.mms"
import { shared_sta_launcher } from "../weapons/shared_sta_launcher.mms"
import { sta_rocket_ammo } from "../projectiles/sta_rocket_ammo.mms"
import { PIT, TUNNEL } from "./garage_pit.mms"
import { STORE } from "./garage_tunnel.mms"

// The garage's weapons, in its coordinates. In the room at the end of the tunnel
// (garage_tunnel.mms), a cabinet with two machine guns, a plasma rifle, a rocket
// launcher and ammo for each. At the closed end of the trench, a crate with a
// machine pistol, a plasma rifle and ammo.
//
// Everything comes back: a weapon RESTOCK seconds after it was last put down,
// ammo that long after it was used. With a socket the weapons are shared with
// the other player; the ammo is each player's own for now.
//
// options: name, socket (null alone), rank, mounts (shared_mounts), loose (a T at
//   the scene's origin, where things go once they're taken).
// Returns { root, shared (each with bind_pointer, connect, disconnect), grips
//   and pistols (for ship_input_controller) }.
type GarageArmoryOptions = { name: str, socket: any, rank: f32, mounts: any, loose: any }

let RESTOCK = 90.0
let BEATS_PER_SECOND = 2.0

let WIDTH = 1.7
let DEPTH = 0.68
let HEIGHT = 1.62
let SIDE = 0.06
// Its shelves' tops, the floor's first.
let SHELVES = [0.08, 0.54, 0.92]
let PAINT = [0.34, 0.46, 0.48]
let SHELF = [0.52, 0.57, 0.53]
let CRATE = [1.15, 0.62]

fn cabinet(name: str) -> any {
    let surface = anime_surface()
    fn part(at: vec3, size: vec3, color: any) -> any {
        return T.position(at[0], at[1], at[2]).scale(size[0], size[1], size[2]) {
            R.cube() { surface C.rgba(color[0], color[1], color[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
    return T {
        name = name
        part([0.0, HEIGHT / 2.0, -(DEPTH - SIDE) / 2.0], [WIDTH, HEIGHT, SIDE], PAINT)
        for side in [-1.0, 1.0] { part([side * (WIDTH - SIDE) / 2.0, HEIGHT / 2.0, 0.0], [SIDE, HEIGHT, DEPTH], PAINT) }
        part([0.0, HEIGHT - SIDE / 2.0, 0.0], [WIDTH, SIDE, DEPTH], PAINT)
        for y in SHELVES { part([0.0, y - 0.03, 0.0], [WIDTH - 2.0 * SIDE, 0.06, DEPTH], SHELF) }
    }
}

export fn garage_armory(options: GarageArmoryOptions) -> any {
    let name = options.name
    let loose = options.loose
    let shared = []
    let grips = []
    let pistols = []
    fn weapon_options(id: str) -> any {
        return { socket = options.socket weapon_id = "garage." + id rank = options.rank mounts = options.mounts
            left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            opaque_bucket = "near" loose = loose
            restock_beats_per_second = BEATS_PER_SECOND restock_seconds = RESTOCK return_when_taken = true restock_alone = true }
    }
    // Each puts its weapon at `at` in `spot`.
    fn add(spot: any, at: vec3, stand: any) {
        let place = T.position(at[0], at[1], at[2]) { stand }
        spot.attach(place)
    }
    fn add_pistol(spot: any, at: vec3, id: str, full_auto: bool) {
        let pistol_options = weapon_options(id)
        if full_auto { pistol_options.full_auto = true }
        let pistol = ship_machine_pistol(name + "_" + id, pistol_options)
        // Its beams are the scene's; only the gun is on the shelf.
        loose.attach(pistol)
        add(spot, at, pistol.stand)
        pistols.push(pistol)
        shared.push(pistol)
    }
    fn add_rifle(spot: any, at: vec3, id: str) {
        let rifle = plasma_rifle(name + "_" + id, weapon_options(id))
        add(spot, at, rifle.root)
        grips.push(rifle.grip)
        shared.push(rifle)
    }
    fn add_launcher(spot: any, at: vec3, id: str) {
        let launcher = shared_sta_launcher(name + "_" + id, weapon_options(id))
        add(spot, at, launcher.root)
        grips.push(launcher.grip)
        shared.push(launcher)
    }
    fn add_ammo(spot: any, at: vec3, id: str, make: any) {
        let slot = moving_restock_slot(name + "_" + id, RESTOCK, BEATS_PER_SECOND, make, loose)
        add(spot, at, slot)
    }

    let store = T.position(STORE.x1 - DEPTH / 2.0 - 0.02, -PIT.depth, (TUNNEL.z0 + TUNNEL.z1) / 2.0).rotation(0.0, -Math.pi / 2.0, 0.0) {
        name = name + "_store"
        cabinet(name + "_cabinet")
    }
    // The top shelf: a machine gun on either side of the launcher.
    add_pistol(store, [-0.52, SHELVES[2] + 0.16, 0.13], "machine_gun_0", true)
    add_pistol(store, [0.52, SHELVES[2] + 0.16, 0.13], "machine_gun_1", true)
    add_launcher(store, [0.0, SHELVES[2] + 0.16, 0.13], "launcher")
    // The middle one: the rifle, then magazines and plasma cells.
    add_rifle(store, [-0.48, SHELVES[1] + 0.13, 0.12], "rifle")
    for i in range(3) {
        add_ammo(store, [0.02 + i * 0.12, SHELVES[1] + 0.045, 0.18], "magazine_" + i, bullet_magazine)
        add_ammo(store, [0.40 + i * 0.12, SHELVES[1] + 0.045, 0.18], "cell_" + i, plasma_rifle_ammo)
    }
    // And rounds for the launcher standing on the lowest, as in
    // sta_ammo_cabinet.mms, every other one of them fast. (Through a function, so
    // that each keeps its own kind when it comes back.)
    fn add_round(i: f32) {
        let fast = i % 2 == 1
        let slot = moving_restock_slot(name + "_round_" + i, RESTOCK, BEATS_PER_SECOND,
            fn(label: str) -> any { return sta_rocket_ammo(label, fast) }, loose)
        let round = T.rotation(Math.pi / 2.0, 0.0, 0.0) { slot }
        add(store, [(i - 2.5) * 0.2, SHELVES[0] + 0.179, 0.10], round)
    }
    for i in range(6) { add_round(i) }

    // Its front along the trench.
    let crate = T.position(PIT.x0 + CRATE[1] / 2.0 + 0.05, -PIT.depth, (PIT.z0 + PIT.z1) / 2.0).rotation(0.0, Math.pi / 2.0, 0.0) {
        name = name + "_crate_spot"
        weapon_crate(name + "_crate", CRATE[0], CRATE[1])
    }
    let deck = CRATE_DECK
    add_pistol(crate, [-0.32, deck + 0.12, 0.02], "crate_pistol", false)
    add_rifle(crate, [0.06, deck + 0.12, 0.02], "crate_rifle")
    for i in range(2) {
        add_ammo(crate, [0.30, deck + 0.045, 0.08 + i * 0.10], "crate_magazine_" + i, bullet_magazine)
        add_ammo(crate, [0.42, deck + 0.045, 0.08 + i * 0.10], "crate_cell_" + i, plasma_rifle_ammo)
    }
    let root = T { name = name store crate }
    return { root = root, shared = shared, grips = grips, pistols = pistols }
}

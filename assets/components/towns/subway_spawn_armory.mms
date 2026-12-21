import { ammo_restock_slot } from "../weapons/weapon_restock.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { shared_mounts } from "../network/shared_mounts.mms"
import { shared_impact } from "../network/shared_impact.mms"
import { sta_ammo_cabinet } from "../sta_ammo_cabinet.mms"
import { share_sta_round_arming } from "../projectiles/sta_rocket_ammo.mms"
import { bullet_magazine } from "../weapons/bullet_magazine.mms"
import { plasma_rifle } from "../weapons/plasma_rifle.mms"
import { plasma_rifle_ammo } from "../weapons/plasma_rifle_ammo.mms"
import { ship_machine_pistol, apply_machine_pistol_impact } from "../weapons/ship_machine_pistol.mms"
import { shared_sta_launcher } from "../weapons/shared_sta_launcher.mms"

// What a player finds by the Subway Station's spawn, against the platform's
// back wall: a rack of three machine pistols with a spare magazine each, a
// stand with two plasma rifles and four spare cells, and a pair of STA
// round cabinets (red, and the fast silver ones: rounds on both thighs let
// you fly), under a sign. The weapons are shared with the other player (as
// Minimal Town's are).
//
// options: socket, rank (the session's grab rank), at ([x, y, z], the
// middle of the row on the floor), yaw (the row faces +Z turned by it),
// can_fire(user) and on_pistol_hit(hit) (optional: combat health),
// launchers (optional: [{ at, yaw, cabinet }], world spots for an STA rocket
// launcher on a stand each, shared and restocking like the rest, with a
// small rocket cabinet beside it when cabinet is true), pistol_racks
// (optional: [{ at, yaw, count, full_auto }], world spots for a rack of
// count machine pistols (2), the full-auto version when full_auto is true,
// with a spare magazine each, shared and restocking like the rest),
// on_rocket_explosion (optional: fn(point) for each launcher
// rocket's explosion, on both machines).
// Returns { root, launcher_stands (their stands, in world space, by spot:
// attach each where it should draw), pistol_rack_stands (the same for the
// racks), launchers, pistols, rifles, grips (for
// ship_input_controller),
// shared (items to bind to the local pointers), connect(group, address),
// disconnect() }.
let RESTOCK_SECONDS = 300.0
let BEATS_PER_SECOND = 2.0

type SubwaySpawnArmoryOptions = {
    socket: any
    rank: any
    at: vec3
    yaw?: f32   // default 0.0
    can_fire?: any
    on_rocket_explosion?: any
    on_pistol_hit?: any
    on_plasma_hit?: any
    launchers?: any
    pistol_racks?: any
}

export fn subway_spawn_armory(options: SubwaySpawnArmoryOptions) -> any {
    let socket = options.socket
    let rank = options.rank
    let at = options.at
    let yaw = 0.0
    if options["yaw"] != null { yaw = options.yaw }
    let material = anime_surface()
    let mounts = shared_mounts()
    let stand_color = [0.46, 0.48, 0.52]
    fn box(position: vec3, size: vec3) -> any {
        return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
            R.cube() { material C.rgba(stand_color[0], stand_color[1], stand_color[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
    fn weapon_options(id: str) -> any {
        return { socket = socket weapon_id = id rank = rank mounts = mounts opaque_bucket = "near"
            left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            restock_beats_per_second = BEATS_PER_SECOND restock_seconds = RESTOCK_SECONDS return_when_taken = true can_fire = options["can_fire"] on_explosion = options["on_rocket_explosion"] }
    }
    let pistol_impacts = shared_impact({ socket = socket name = "subway.pistols" apply = apply_machine_pistol_impact oriented = true })
    let pistols = []
    for i in range(3) {
        let pistol_options = weapon_options("subway.pistol." + i)
        pistol_options.ammunition = 96
        pistol_options.shared_impacts = pistol_impacts
        if options["on_pistol_hit"] { pistol_options.on_hit = options.on_pistol_hit }
        pistols.push(ship_machine_pistol("subway_machine_pistol_" + i, pistol_options))
    }
    let rifles = []
    for i in range(2) {
        let rifle_options = weapon_options("subway.plasma." + i)
        if options["on_plasma_hit"] { rifle_options.on_hit = options.on_plasma_hit }
        rifles.push(plasma_rifle("subway_plasma_rifle_" + i, rifle_options))
    }
    let round_arming = share_sta_round_arming(socket)

    let rack = T.position(-2.2, 0.0, 0.0) {
        name = "subway_pistol_rack"
        box([0.0, 0.48, 0.0], [2.5, 0.96, 0.75])
        for slot in range(3) {
            T.position((slot - 1.0) * 0.84, 1.04, 0.0) { pistols[slot] }
            T.position((slot - 1.0) * 0.84 + 0.22, 1.02, 0.24) {
                ammo_restock_slot("subway_magazine_" + slot, RESTOCK_SECONDS, BEATS_PER_SECOND, bullet_magazine)
            }
        }
    }
    let rifle_roots = []
    for rifle in rifles { rifle_roots.push(rifle.root) }
    let rifle_stand = T.position(0.0, 0.0, 0.0) {
        name = "subway_rifle_stand"
        box([0.0, 0.48, 0.0], [1.4, 0.96, 0.55])
        T.position(-0.4, 1.04, 0.0) { rifle_roots[0] }
        T.position(0.25, 1.04, 0.0) { rifle_roots[1] }
        for i in range(4) {
            T.position(-0.5 + i * 0.32, 0.98, 0.2) {
                ammo_restock_slot("subway_plasma_cell_" + i, RESTOCK_SECONDS, BEATS_PER_SECOND, plasma_rifle_ammo)
            }
        }
    }
    let cabinets = T.position(1.9, 0.0, 0.0) {
        name = "subway_sta_cabinets"
        T.position(-0.49, 0.0, 0.0) { sta_ammo_cabinet("subway_sta_red", { shelves = 2 restock_seconds = RESTOCK_SECONDS beats_per_second = BEATS_PER_SECOND fast = false }) }
        T.position(0.49, 0.0, 0.0) { sta_ammo_cabinet("subway_sta_silver", { shelves = 2 restock_seconds = RESTOCK_SECONDS beats_per_second = BEATS_PER_SECOND fast = true }) }
    }
    let sign_text = Text { "Do not leave baggage unattended" C.rgba(0.98, 0.86, 0.25, 1.0) }
    let sign = T.position(0.0, 2.9, -0.35) {
        name = "subway_baggage_sign"
        Raycastable.disabled()
        T.scale(4.4, 0.42, 0.04) { R.cube() { material C.rgba(0.12, 0.13, 0.16, 1.0) } }
        T.position(-2.0, -0.07, 0.03).scale(0.17, 0.17, 0.17) { sign_text }
    }
    let root = T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0) {
        name = "subway_spawn_armory"
        rack
        rifle_stand
        cabinets
        sign
    }
    // Launchers on stands of their own, wherever the scene puts them.
    let launchers = []
    let launcher_stands = []
    if options["launchers"] {
        for i in range(len(options.launchers)) {
            let spot = options.launchers[i]
            let launcher = shared_sta_launcher("subway_sta_launcher_" + i, weapon_options("subway.sta." + i))
            launchers.push(launcher)
            let stand = T.position(spot.at[0], spot.at[1], spot.at[2]).rotation(0.0, spot.yaw, 0.0) {
                name = "subway_launcher_stand_" + i
                box([0.0, 0.48, 0.0], [0.55, 0.96, 0.55])
                T.position(0.0, 1.04, 0.0) { launcher.root }
            }
            if spot["cabinet"] == true {
                let rounds = T.position(0.9, 0.0, 0.0) { sta_ammo_cabinet("subway_sta_launcher_rounds_" + i, { shelves = 2 restock_seconds = RESTOCK_SECONDS beats_per_second = BEATS_PER_SECOND fast = false }) }
                stand.attach(rounds)
            }
            launcher_stands.push(stand)
        }
    }
    // Pistol racks of their own, wherever the scene puts them.
    let pistol_rack_stands = []
    if options["pistol_racks"] {
        for r in range(len(options.pistol_racks)) {
            let spot = options.pistol_racks[r]
            let count = 2
            if spot["count"] != null { count = spot.count }
            let width = 0.84 * count
            let stand = T.position(spot.at[0], spot.at[1], spot.at[2]).rotation(0.0, spot.yaw, 0.0) {
                name = "subway_pistol_rack_" + r
                box([0.0, 0.48, 0.0], [width, 0.96, 0.6])
            }
            for i in range(count) {
                let pistol_options = weapon_options("subway.pistol.rack." + r + "." + i)
                if spot["full_auto"] == true { pistol_options.full_auto = true } else { pistol_options.ammunition = 96 }
                pistol_options.shared_impacts = pistol_impacts
                if options["on_pistol_hit"] { pistol_options.on_hit = options.on_pistol_hit }
                let pistol = ship_machine_pistol("subway_rack_" + r + "_machine_pistol_" + i, pistol_options)
                pistols.push(pistol)
                let x = (i - (count - 1) / 2.0) * 0.84
                let pistol_spot = T.position(x, 1.04, 0.0) { pistol }
                let magazine = T.position(x + 0.22, 1.02, 0.18) {
                    ammo_restock_slot("subway_rack_" + r + "_magazine_" + i, RESTOCK_SECONDS, BEATS_PER_SECOND, bullet_magazine)
                }
                stand.attach(pistol_spot)
                stand.attach(magazine)
            }
            pistol_rack_stands.push(stand)
        }
    }
    let shared = []
    for launcher in launchers { shared.push(launcher) }
    for pistol in pistols { shared.push(pistol) }
    for rifle in rifles { shared.push(rifle) }
    let grips = []
    for rifle in rifles { grips.push(rifle.grip) }
    for launcher in launchers { grips.push(launcher.grip) }
    fn connect(group: any, address: any) {
        for item in shared { item.connect(group, address) }
        pistol_impacts.connect(group, address)
        round_arming.connect(group, address)
    }
    fn disconnect() {
        for item in shared { item.disconnect() }
        pistol_impacts.disconnect()
        round_arming.disconnect()
    }
    return { root = root launcher_stands = launcher_stands pistol_rack_stands = pistol_rack_stands launchers = launchers pistols = pistols rifles = rifles
        grips = grips shared = shared connect = connect disconnect = disconnect }
}

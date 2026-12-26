import { anime_surface } from "./materials/anime_surface.mms"
import { ship_machine_pistol } from "./weapons/ship_machine_pistol.mms"
import { shared_sta_launcher } from "./weapons/shared_sta_launcher.mms"
import { plasma_rifle } from "./weapons/plasma_rifle.mms"
import { bullet_magazine } from "./weapons/bullet_magazine.mms"
import { ammo_restock_slot } from "./weapons/weapon_restock.mms"
import { plasma_rifle_ammo } from "./weapons/plasma_rifle_ammo.mms"
import { sta_rocket_ammo } from "./projectiles/sta_rocket_ammo.mms"
import { ROCKET_RESTOCK_SECONDS } from "./sta_ammo_cabinet.mms"

// Cabinets by the spawn stop drawing this far away (their colliders stay),
// so they're gone before the platforms turn to boxes (PLATFORM_LOD). The
// guns hide at the same distance by their own LODs (weapon_lod), which move
// with them: a dropped one can stay parented to its cabinet.
export let EQUIPMENT_HIDE: f32 = 40.0
let AMMO_RESTOCK_SECONDS = 300.0

// Every weapon cabinet has a machine gun (the full-auto pistol) beside its
// pistol. layout may also set guns_per_kind (2: that many plasma rifles a
// weapon cabinet), ammo_per_kind (6: of each kind an ammo cabinet),
// ammo_rockets (false leaves its rocket shelf out) and security_rack (false:
// no rack for a security room).
// mounts (optional): the scene's shared_mounts(), so a gun worn in an
// equipment slot (share_equipment_slots) rides it on the peer too.
export fn radio_tower_armory(layout: any, socket: any, rank: f32, stock: any, health: any, on_rocket: any, raiders: any, mounts: any) -> any {
    let material = anime_surface()
    let root = T { name = "radio_tower_armories" }
    let guns = []
    let pistols = []
    let grips = []
    let cabinet_views = []
    let guns_per_kind = 2
    let ammo_per_kind = 6
    let ammo_rockets = layout["ammo_rockets"] != false
    if layout["guns_per_kind"] != null { guns_per_kind = layout.guns_per_kind }
    if layout["ammo_per_kind"] != null { ammo_per_kind = layout.ammo_per_kind }

    fn section(position: vec3, size: vec3, color: vec3) -> any {
        return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
            R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) Raycastable.enabled() }
        }
    }
    fn cabinet(label: str, width: f32, shelves: any, contents: any) -> any {
        let height = 1.52
        let depth = 0.68
        let paint = [0.34, 0.46, 0.48]
        let shelf_color = [0.52, 0.57, 0.53]
        let view = T {
            name = label + "_view"
            section([0.0, height / 2.0, -depth / 2.0], [width, height, 0.10], paint)
            for side in [-1.0, 1.0] {
                section([side * width / 2.0, height / 2.0, 0.0], [0.10, height, depth], paint)
            }
            section([0.0, height, 0.0], [width + 0.10, 0.10, depth], paint)
            for y in shelves { section([0.0, y - 0.045, 0.0], [width, 0.09, depth], shelf_color) }
        }
        cabinet_views.push(view)
        let far_off = LOD.hysteresis(1.0) {
            name = label + "_lod"
            view
            LOD.level(EQUIPMENT_HIDE) {}
        }
        return T {
            name = label
            far_off
            contents
        }
    }
    fn weapon_options(id: str) -> any {
        return { socket = socket rank = rank weapon_id = "radio." + id mounts = mounts
            left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            restock_beats_per_second = 2.0 restock_seconds = 300.0 return_when_taken = true
            can_fire = health.can_fire
            // Each gun hides by its own distance, wherever it is (weapon_lod).
            hide_beyond = EQUIPMENT_HIDE }
    }
    // loose: null, or (a cabinet that moves) where its things go once taken.
    fn weapons(side: str, loose: any) -> any {
        let name = "radio_" + side
        let launcher_options = weapon_options(name + "_sta")
        launcher_options.on_explosion = on_rocket
        launcher_options.loose = loose
        let launcher = shared_sta_launcher(name + "_sta", launcher_options)
        guns.push(launcher)
        grips.push(launcher.grip)
        let contents = T {
            T.position(0.0, 1.04, 0.14) { launcher.root }
            for i in range(guns_per_kind) {
                let rifle_options = weapon_options(name + "_plasma_" + i)
                rifle_options.loose = loose
                rifle_options.on_hit = fn(hit) {
                    health.plasma_hit(hit)
                    if raiders.group { raiders.group.plasma_hit(hit) }
                }
                let rifle = plasma_rifle(name + "_plasma_" + i, rifle_options)
                guns.push(rifle)
                grips.push(rifle.grip)
                T.position(-0.46 + 0.92 * i, 0.69, 0.12) { rifle.root }
            }
        }
        // Either side of the launcher: the machine gun, as on the security
        // room's rack, and a pistol.
        for i in range(2) {
            let pistol_options = weapon_options(name + "_pistol_" + i)
            if i == 0 { pistol_options.full_auto = true }
            pistol_options.loose = loose
            pistol_options.on_hit = fn(hit) {
                health.pistol_hit(hit)
                if raiders.group { raiders.group.pistol_hit(hit) }
            }
            let pistol = ship_machine_pistol(name + "_pistol_" + i, pistol_options)
            guns.push(pistol)
            pistols.push(pistol)
            let spot = T.position(-0.46 + 0.92 * i, 1.03, 0.15) {}
            contents.attach(spot)
            if loose {
                root.attach(pistol)
                spot.attach(pistol.stand)
            } else { spot.attach(pistol) }
        }
        return cabinet(name + "_weapon_cabinet", 1.55, [0.48, 0.84], contents)
    }
    // Red rounds and the fast silver ones, alternating along the shelf.
    fn rounds(label: str) -> any { return sta_rocket_ammo(label, false) }
    fn silver_rounds(label: str) -> any { return sta_rocket_ammo(label, true) }
    let round_kinds = [rounds, silver_rounds]
    fn ammo(side: str, loose: any) -> any {
        let name = "radio_" + side + "_ammo"
        let contents = LOD.radius(0.0).hysteresis(0.0) {
            LOD.level(8.0) {}
            for i in range(ammo_per_kind) {
                let x = -0.52 + 1.05 / Math.max(1.0, ammo_per_kind - 1.0) * i
                T.position(x, 0.44, 0.13) { stock.add_slot(name + "_bullet_" + i, bullet_magazine, AMMO_RESTOCK_SECONDS, loose) }
                T.position(x, 0.80, 0.13) { stock.add_slot(name + "_plasma_" + i, plasma_rifle_ammo, AMMO_RESTOCK_SECONDS, loose) }
                if ammo_rockets {
                    T.position(x, 1.19, 0.13).rotation(Math.pi / 2.0, 0.0, 0.0) {
                        stock.add_slot(name + "_rocket_" + i, round_kinds[i % 2], ROCKET_RESTOCK_SECONDS, loose)
                    }
                }
            }
        }
        let shelves = [0.40, 0.76]
        if ammo_rockets { shelves.push(1.04) }
        return cabinet(name + "_cabinet", 1.42, shelves, contents)
    }
    // The security room's rack: three full-auto machine pistols with a spare
    // magazine each, where the Subway Station's two stand (in the station's
    // own coordinates). The scene attaches it to the room's extras so it
    // draws with the room. Check the wider rack against the doorway in XR.
    let security_rack = null
    if layout["security_rack"] != false {
        security_rack = T.position(-42.4, 0.0, -47.85).rotation(0.0, -Math.pi / 2.0, 0.0) {
            name = "radio_security_pistol_rack"
            T.position(0.0, 0.48, 0.0).scale(1.92, 0.96, 0.6) {
                R.cube() { material C.rgba(0.46, 0.48, 0.52, 1.0) }
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
            }
        }
        for i in range(3) {
            let rack_options = weapon_options("security_pistol_" + i)
            rack_options.full_auto = true
            rack_options.on_hit = fn(hit) {
                health.pistol_hit(hit)
                if raiders.group { raiders.group.pistol_hit(hit) }
            }
            let pistol = ship_machine_pistol("radio_security_pistol_" + i, rack_options)
            guns.push(pistol)
            pistols.push(pistol)
            let x = (i - 1.0) * 0.56
            let pistol_spot = T.position(x, 1.04, 0.0) { pistol }
            let magazine = T.position(x + 0.2, 1.02, 0.18) {
                ammo_restock_slot("radio_security_magazine_" + i, 300.0, 2.0, bullet_magazine)
            }
            security_rack.attach(pistol_spot)
            security_rack.attach(magazine)
        }
    }
    // One weapon cabinet and one ammo cabinet on the east and west blocks,
    // or the layout's own armory_spots ({ side, x, y, z, yaw, ammo_z, ammo_x }:
    // a weapon cabinet, and an ammo cabinet at ammo_z (and ammo_x, x by
    // default) if it has one, and parent (optional): something that moves
    // to put them on, x, y, z and yaw being in its frame. Each
    // weapon cabinet stands under its own transform (spots, by side), which
    // a scene can move once it knows where it goes.
    let placements = []
    if layout["armory_spots"] { placements = layout.armory_spots }
    if !layout["armory_spots"] {
        for i in [0, 3] {
            let platform = layout.ring[i]
            let side = "east"
            let yaw = Math.pi / 2.0
            let x = platform.x + 1.25
            if i == 3 { side = "west" yaw = -yaw x = platform.x - 1.25 }
            if layout["cabinets_near"] {
                x = platform.x - 2.0
                if i == 3 { x = platform.x + 2.0 }
            }
            placements.push({ side = side yaw = yaw x = x y = platform.top z = -0.85 ammo_z = 1.25 })
        }
    }
    let spots = []
    for spot in placements {
        let parent = root
        let loose = null
        if spot["parent"] {
            parent = spot.parent
            loose = root
        }
        let weapon_spot = T.position(spot.x, spot.y, spot.z).rotation(0.0, spot.yaw, 0.0) {
            name = "radio_armory_" + spot.side
            weapons(spot.side, loose)
        }
        parent.attach(weapon_spot)
        spots.push({ side = spot.side root = weapon_spot })
        if spot["ammo_z"] != null {
            let ammo_x = spot.x
            if spot["ammo_x"] != null { ammo_x = spot.ammo_x }
            let ammo_spot = T.position(ammo_x, spot.y, spot.ammo_z).rotation(0.0, spot.yaw, 0.0) { ammo(spot.side, loose) }
            parent.attach(ammo_spot)
        }
    }
    fn bind_pointer(pointer: any) {
        for gun in guns { gun.bind_pointer(pointer) }
    }
    fn connect(group: any, address: any) {
        for gun in guns { gun.connect(group, address) }
        stock.connect(group, address)
    }
    fn disconnect() {
        for gun in guns { gun.disconnect() }
        stock.disconnect()
    }
    return { root = root bind_pointer = bind_pointer connect = connect disconnect = disconnect
        grips = grips pistols = pistols security_rack = security_rack spots = spots
        set_cabinets_visible = fn(visible) { for view in cabinet_views { view.set_rendered(visible) } }
    }
}

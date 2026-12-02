import { shared_impact } from "../network/shared_impact.mms"
import { shared_player_health } from "../network/shared_player_health.mms"
import { arena_shields } from "../network/arena_shields.mms"
import { arena_audio } from "../arena_audio.mms"
import { shared_mounts } from "../network/shared_mounts.mms"
import { sakura_pickup_fleet } from "../vehicles/sakura_pickup_fleet.mms"
import { mountable_turret, sta_ammo_pile } from "../mountable_turret.mms"
import { vehicle_respawn_pedestal } from "../vehicles/vehicle_respawn_pedestal.mms"
import { ship_input_controller } from "../ship_input_controller.mms"
import { shared_sta_launcher } from "../weapons/shared_sta_launcher.mms"
import { sta_ammo_cabinet } from "../sta_ammo_cabinet.mms"
import { on_sta_round_detonated, share_sta_round_arming } from "../projectiles/sta_rocket_ammo.mms"
import { bullet_magazine } from "../weapons/bullet_magazine.mms"
import { plasma_rifle } from "../weapons/plasma_rifle.mms"
import { plasma_rifle_ammo } from "../weapons/plasma_rifle_ammo.mms"
import { ship_machine_pistol, apply_machine_pistol_impact } from "../weapons/ship_machine_pistol.mms"
import { sakura_mitten_squad } from "../targets/sakura_mitten_squad.mms"
import { button } from "../button.mms"
import { friendly_driver } from "../characters/friendly_driver.mms"

// Minimal Town's fight (examples/minimal-town.mms), placed on its buildings
// (minimal_town_buildings): shared player health and damage sounds; a pickup
// with a plasma turret parked on each roof facing its way down, plus the
// Mittens' own truck in front of their base; pistol racks with spare
// magazines, STA launchers and rocket cabinets, and plasma rifles with spare
// cells on the main roof and at the Mitten base; shield pickups; and the
// Mitten squad (run by the host) with its add and remove pedestals, and a
// friendly driver (Miku, or Mitten if Miku's model won't load) who takes the
// home team's truck around the town.
//
// options:
//   socket, grab_rank, is_host  the session's channel socket and roles
//   town         minimal_town_buildings(...)
//   local        the local rooftop player (built with shield_mount = true)
//   remote_anchor  the transform that rides the peer's shield mount
//   invulnerable optional: NPC hits on the local player land on nothing
// Returns the parts the scene wires to players and peers, with
// connect(group, address), disconnect() and tick(dt) (the 20 Hz send tick).
export fn minimal_town_arena(options: any): any {
    let socket = options.socket
    let grab_rank = options.grab_rank
    let town = options.town
    let layout = town.layout
    let roof_x = layout.roof_x
    let roof_height = layout.roof_height
    let storey_height = layout.storey_height
    let row = layout.row
    let row_z = layout.row_z
    let mitten_base = layout.mitten_base
    let pickup_parking = layout.pickup_parking
    let box = town.box
    let pink = town.colors.pink
    let white = town.colors.white
    let local = options.local
    let remote_anchor = options.remote_anchor
    let root = T { name = "minimal_town_arena" }

    let combat_health = shared_player_health(socket)
    root.attach(combat_health.root)
    let arena_sounds = arena_audio()
    root.attach(arena_sounds.root)
    combat_health.bind_damage(arena_sounds.damage)
    // Shared items mounted on these frames (the truck bed) sync by one event each.
    let mounts = shared_mounts()
    let encounter = { squad = null }
    // Each truck spawns with a plasma turret on the back of its bed, facing out
    // over the tailgate, and spare rounds (6 silver, 3 red) piled at the front
    // right. In the cargo frame the bed floor is 0.04 below the origin.
    // Every turret built gets the weapon input; one nobody holds ignores it.
    let turret_state = { list = [] }
    fn truck_cargo(vehicle_id: any): any {
        let turret = mountable_turret("sakura_truck_turret", {
            socket = socket channel = vehicle_id + ".turret" separate_footing = true gun = "plasma"
            left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            can_fire = combat_health.can_fire
            on_hit = fn(hit) { if encounter.squad { encounter.squad.plasma_hit(hit.hit_point) } }
        })
        turret_state.list.push(turret)
        let turret_root = turret.root
        let turret_footing = turret.footing
        // Bind with let: a component written inline in a table stays unbuilt.
        let cargo = T {
            name = "sakura_truck_cargo"
            T.position(0.0, -0.04, 0.52).rotation(0.0, Math.pi, 0.0) { turret_root }
            // Named per truck life, so arming syncs to this truck's rounds only.
            T.position(0.45, -0.04, -0.5) { sta_ammo_pile(vehicle_id + "_spare_rounds", 6, 3) }
        }
        let footing = T.position(0.0, -0.04, 0.52).rotation(0.0, Math.pi, 0.0) { turret_footing }
        return { root = cargo footing = footing connect = turret.connect disconnect = turret.disconnect }
    }
    // The Mittens' truck first (its crew drive it from the ground in front of
    // their base), then the home team's on the road in front of the main
    // building (the friendly driver's), then one on each other roof facing its
    // way down: yaw -pi/2 faces +X, 0 faces -Z. The Mitten base's faces its
    // ramp along the west edge; the west row building's faces east toward the
    // base.
    let home_truck = [roof_x, -0.23, -9.5]
    let truck_slots = [
        { x = pickup_parking[0] y = -0.23 z = pickup_parking[1] yaw = -Math.pi / 2.0 },
        { x = home_truck[0] y = home_truck[1] z = home_truck[2] yaw = -Math.pi / 2.0 },
        { x = mitten_base[0] - 5.2 y = storey_height z = mitten_base[2] + 2.8 yaw = 0.0 },
        { x = row[0].x + 1.0 y = storey_height z = row_z - 1.0 yaw = -Math.pi / 2.0 },
    ]
    let pickups = sakura_pickup_fleet(socket, grab_rank, mounts, -0.23, true, pickup_parking,
        { bed_cargo = truck_cargo slots = truck_slots })
    root.attach(pickups.root)
    // Moved off the truck's line, beside the Mitten pedestals.
    let truck_pedestal = vehicle_respawn_pedestal(town.hardware, pickups.respawn)
    let truck_pedestal_spot = T.position(roof_x + 4.1, roof_height, 3.4) { truck_pedestal }
    root.attach(truck_pedestal_spot)
    fn weapon_options(id: any): any {
        return { socket = socket weapon_id = id rank = grab_rank mounts = mounts opaque_bucket = "near"
            left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            can_fire = combat_health.can_fire restock_beats_per_second = 2.0 }
    }
    let pistol_impacts = shared_impact({ socket = socket name = "arena.pistols" apply = apply_machine_pistol_impact })
    fn make_pistol(index: any): any {
        let label = "rooftop_machine_pistol"
        if index > 1 { label = label + "_" + index }
        let options = weapon_options("arena.pistol." + index)
        options.ammunition = 96
        options.shared_impacts = pistol_impacts
        options.on_hit = fn(hit) {
            combat_health.pistol_hit(hit)
            if hit.source_user != null && encounter.squad { encounter.squad.pistol_hit(hit) }
        }
        return ship_machine_pistol(label, options)
    }
    let pistols = [
        make_pistol(1), make_pistol(2), make_pistol(3), make_pistol(4), make_pistol(5), make_pistol(6),
    ]
    // Each rack also holds a spare magazine in front of each pistol: push one
    // into a pistol's handle to refill it to 128 rounds.
    fn pistol_rack(label: any, first: any, x: any, y: any, z: any): any {
        return T.position(x, y, z) {
            name = label
            box([0.0, 0.48, 0.0], [2.5, 0.96, 0.75], pink)
            for slot in range(3) {
                T.position((slot - 1.0) * 0.84, 1.04, 0.0) { pistols[first + slot] }
                T.position((slot - 1.0) * 0.84 + 0.22, 1.02, 0.24) { bullet_magazine(label + "_magazine_" + slot) }
            }
        }
    }
    root.attach(pistol_rack("sakura_twilight_main_pistol_rack", 0, roof_x - 2.25, roof_height, -3.25))
    root.attach(pistol_rack("sakura_twilight_row_pistol_rack", 3, row[1].x - 1.9, storey_height, row[1].z + 3.8))
    fn make_launcher(label: any, id: any, fast_rocket: any): any {
        let options = weapon_options(id)
        options.fast_rocket = fast_rocket
        options.on_explosion = fn(point) {
            // Until rockets have their own explosion sound, use the damage cue.
            arena_sounds.damage(1.0)
            combat_health.rocket_splash(point)
            if encounter.squad { encounter.squad.rocket_splash(point) }
        }
        return shared_sta_launcher(label, options)
    }
    let launcher = make_launcher("rooftop_sta_launcher", "arena.sta.1")
    let street_launcher = make_launcher("sakura_twilight_row_sta_launcher", "arena.sta.2", true)
    fn weapon_stand(x: any, weapon: any): any {
        return T.position(x, roof_height, -3.1) {
            T.position(0.0, 1.04, 0.0) { weapon }
            box([0.0, 0.48, 0.0], [0.55, 0.96, 0.55], pink)
        }
    }
    root.attach(weapon_stand(roof_x + 1.55, launcher.root))
    // Red and silver rounds each fill their own small two-shelf cabinet; the
    // pair stands side by side.
    fn ammo_cabinets(label: any): any {
        return T {
            name = label
            T.position(-0.49, 0.0, 0.0) { sta_ammo_cabinet(label + "_red", { shelves = 2 fast = false }) }
            T.position(0.49, 0.0, 0.0) { sta_ammo_cabinet(label + "_silver", { shelves = 2 fast = true }) }
        }
    }
    // Bind with let: a component written inline as an argument stays unbuilt.
    let main_cabinets = T.position(roof_x + 2.65, roof_height, -4.15) {
        ammo_cabinets("twilight_sta_ammo_cabinet")
    }
    root.attach(main_cabinets)
    let street_launcher_root = street_launcher.root
    let street_stand = T.position(row[1].x - 1.4, storey_height, row[1].z + 1.3) {
        T.position(0.0, 1.04, 0.0) { street_launcher_root }
        box([0.0, 0.48, 0.0], [0.55, 0.96, 0.55], pink)
        T.position(-1.8, 0.0, -0.4) { ammo_cabinets("sakura_twilight_row_sta_ammo_cabinet") }
    }
    root.attach(street_stand)
    // Plasma rifles (200 shots; they spin up and overheat), each on a stand with
    // two spare cells: push a cell into the handle to refill. Bolts hurt Mittens.
    fn make_rifle(label: any, id: any): any {
        let options = weapon_options(id)
        options.on_hit = fn(hit) { if encounter.squad { encounter.squad.plasma_hit(hit.hit_point) } }
        return plasma_rifle(label, options)
    }
    let rifles = [
        make_rifle("minimal_town_plasma_rifle", "arena.plasma.1"),
        make_rifle("minimal_town_row_plasma_rifle", "arena.plasma.2"),
    ]
    fn rifle_stand(label: any, position: any, rifle: any): any {
        let rifle_root = rifle.root
        return T.position(position[0], position[1], position[2]) {
            name = label
            box([0.0, 0.48, 0.0], [1.0, 0.96, 0.55], pink)
            T.position(-0.2, 1.04, 0.0) { rifle_root }
            T.position(0.25, 0.98, -0.1) { plasma_rifle_ammo(label + "_cell_1") }
            T.position(0.38, 0.98, 0.1) { plasma_rifle_ammo(label + "_cell_2") }
        }
    }
    // Between the pistol rack and the launcher, and beside the street launcher.
    root.attach(rifle_stand("minimal_town_rifle_stand", [roof_x, roof_height, -3.1], rifles[0]))
    root.attach(rifle_stand("minimal_town_row_rifle_stand", [row[1].x + 1.0, storey_height, row[1].z + 1.3], rifles[1]))
    // Rounds go live when first handled; the peer arms its copy by name.
    let round_arming = share_sta_round_arming(socket)
    // A shot round's blast hurts players and the squad like a fired rocket's.
    on_sta_round_detonated(fn(point, fast) {
        arena_sounds.damage(1.0)
        combat_health.rocket_splash(point)
        if encounter.squad { encounter.squad.rocket_splash(point) }
    })
    ship_input_controller(false, [launcher.grip, street_launcher.grip, rifles[0].grip, rifles[1].grip], pistols, fn(kind, event) {
        for turret in turret_state.list { turret.ship_input(kind, event) }
    })

    // Shield pickups: two on the main roof, one on the west row roof, and one
    // down the road toward the radio tower.
    let shields = arena_shields(socket, grab_rank, mounts, local, { root = remote_anchor shield_mount = remote_anchor },
        [[roof_x - 0.85, roof_height + 0.24, -1.35], [roof_x + 0.85, roof_height + 0.24, -1.35],
            [row[0].x + 2.0, storey_height + 0.24, row_z + 2.5], [130.0, 0.8, -15.0]],
        combat_health.can_fire)
    root.attach(shields.root)
    combat_health.bind_shields(shields)

    // The host runs the squad. Both peers can add or remove Mittens from the roof.
    let local_hit = combat_health.local_hit
    if options["invulnerable"] == true { local_hit = fn(points) {} }
    let squad = sakura_mitten_squad({
        base = mitten_base parking = pickup_parking ground_y = -0.23 pickups = pickups layout = layout.rooftop
        socket = socket host = options.is_host health_view = local.health_view on_damage = arena_sounds.damage
        players = [
            { mount = local.shield_mount alive = combat_health.alive hit = local_hit },
            { mount = remote_anchor alive = combat_health.remote_alive hit = combat_health.remote_hit },
        ]
    })
    root.attach(squad.root)
    encounter.squad = squad
    fn mitten_pedestal(name: any, label: any, x: any, z: any, tint: any, action: any): any {
        let control = button(label, { compact = true background_color = tint color = [0.12, 0.07, 0.15, 1.0] width = 6.6 height = 1.7 })
        let face = T.position(-0.29, 1.17, 0.23).scale(0.086, 0.086, 0.086) {
            name = name + "_control"
            LayoutRoot { available_width(7.0) available_height(2.0) control }
        }
        on(control, "Click", fn(event) { action() })
        let pedestal = T.position(x, roof_height, z).rotation(0.0, Math.pi, 0.0) {
            name = name
            box([0.0, 0.08, 0.0], [0.50, 0.16, 0.48], white)
            box([0.0, 0.58, 0.0], [0.22, 0.84, 0.26], white)
            box([0.0, 1.10, 0.0], [0.65, 0.20, 0.40], white)
            face
        }
        return { root = pedestal control = control }
    }
    let add_mitten = mitten_pedestal("sakura_twilight_spawn_mitten", "Add Mitten 0/4", roof_x + 2.6, 3.4,
        [0.59, 0.77, 0.57, 1.0], fn() { squad.press(true) })
    root.attach(add_mitten.root)
    squad.bind_readout(add_mitten.control.query("text"))
    root.attach(mitten_pedestal("sakura_twilight_remove_mitten", "Remove Mitten", roof_x + 3.31, 3.4,
        [0.85, 0.50, 0.55, 1.0], fn() { squad.press(false) }).root)

    // The friendly driver appears on the ground ahead of the home truck,
    // walks round to the driver's door (north side), gets in and drives a loop:
    // east along the road, north up the cross road, west past the Mitten base
    // and back down to the road. Only the host spawns her (she isn't shared
    // with the peer yet; the truck's motion is).
    let loop_y = -0.23
    let cross_x = layout.cross_road.x
    let driver_loop = [[cross_x, loop_y, -13.0], [cross_x, loop_y, -55.0], [-45.0, loop_y, -55.0], [-45.0, loop_y, -13.0]]
    let driver_label = { text = null }
    fn show_driver(text) { if driver_label.text { driver_label.text.set_text(text) } }
    let friendly = friendly_driver({
        prefix = "minimal_town_friendly_driver" avatar = "miku" fallback = "mitten"
        fleet = pickups slot = 1 ground_y = -0.23 loop = driver_loop
        position = [home_truck[0] + 5.0, -0.23, home_truck[2] - 3.0] yaw = Math.pi / 2.0
        health_view = local.health_view
        on_status = show_driver
    })
    root.attach(friendly.root)
    fn toggle_driver() {
        if !options.is_host { return }
        if friendly.present() {
            friendly.remove()
            show_driver("Spawn driver")
        } else {
            friendly.spawn()
        }
    }
    let driver_title = "Spawn driver"
    if !options.is_host { driver_title = "Driver (host)" }
    let driver_pedestal = mitten_pedestal("minimal_town_driver_pedestal", driver_title, roof_x + 5.0, 3.4,
        [0.55, 0.80, 0.95, 1.0], toggle_driver)
    root.attach(driver_pedestal.root)
    driver_label.text = driver_pedestal.control.query("text")

    // Shared with the peer, and bound to the local pointers by the scene.
    let shared_items = [launcher, street_launcher, rifles[0], rifles[1]]
    fn connect(group: any, address: any) {
        combat_health.connect(group, address)
        shields.connect(group, address)
        round_arming.connect(group, address)
        for item in shared_items { item.connect(group, address) }
        for item in pistols { item.connect(group, address) }
        pistol_impacts.connect(group, address)
        squad.connect(group, address)
        pickups.connect(group, address)
    }
    fn disconnect() {
        combat_health.disconnect()
        shields.disconnect()
        round_arming.disconnect()
        for item in shared_items { item.disconnect() }
        for item in pistols { item.disconnect() }
        pistol_impacts.disconnect()
        squad.disconnect()
        pickups.disconnect()
    }
    fn tick(dt: any) {
        pickups.tick(dt)
        squad.tick(dt)
    }
    return {
        root = root combat_health = combat_health arena_sounds = arena_sounds mounts = mounts
        pickups = pickups pistols = pistols rifles = rifles launcher = launcher street_launcher = street_launcher
        shields = shields squad = squad shared_items = shared_items
        connect = connect disconnect = disconnect tick = tick
    }
}

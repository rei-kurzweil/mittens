// View flags: XR-only by default. Set use_desktop = true (and use_xr = false)
// for a desktop window. Network role is separate (commands below).
let use_xr = true
let use_desktop = false
let start_in_third_person = false
// Starting avatars also serve as the peer's fallback if an optional model is unavailable.
// Supported: "mitten", "lumae".
let host_avatar = "mitten"
let client_avatar = "mitten"

import { f32, str, vec3, vec4 } from "types"

import { shared_grabbable } from "../assets/components/network/shared_grabbable.mms"
import { shared_impact } from "../assets/components/network/shared_impact.mms"
import { shared_player_health } from "../assets/components/network/shared_player_health.mms"
import { arena_shields } from "../assets/components/network/arena_shields.mms"
import { arena_audio } from "../assets/components/arena_audio.mms"
import { player_death } from "../assets/components/player_death.mms"
import { player_down_hooks } from "../assets/components/characters/downed.mms"
import { shared_mounts } from "../assets/components/network/shared_mounts.mms"
import { controller_hand_curls } from "../assets/components/network/controller_hand_curls.mms"
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { require_leg_rockets_for_flight } from "../assets/components/characters/rocket_flight_equipment.mms"
import { avatar_picker_panel } from "../assets/components/panels/avatar_picker_panel.mms"
import { graphics_settings_panel } from "../assets/components/panels/graphics_settings_panel.mms"
import { avatar_settings_panel } from "../assets/components/panels/avatar_settings_panel.mms"
import { mirror_panel } from "../assets/components/panels/mirror_panel.mms"
import { input_settings_panel } from "../assets/components/panels/input_settings_panel.mms"
import { dock, dock_dropzone } from "../assets/components/ui/dock.mms"
import { anime_surface_definition } from "../assets/components/materials/anime_surface.mms"
import { pool_tile_material } from "../assets/components/materials/pool_tiles.mms"
import { pool_building, pool_building_with_stairs } from "../assets/components/buildings/pool_building.mms"
import { sakura_rooftop_layout, sakura_rooftop_link } from "../assets/components/buildings/sakura_rooftop_link.mms"
import { lamp } from "../assets/components/lamp.mms"
import { sakura_twilight_street } from "../assets/components/buildings/sakura_twilight_street.mms"
import { sakura_twilight_lighting } from "../assets/components/buildings/sakura_twilight_lighting.mms"
import { sakura_tree } from "../assets/components/plants/sakura_tree.mms"
import { sakura_pickup_fleet } from "../assets/components/vehicles/sakura_pickup_fleet.mms"
import { mountable_turret, sta_ammo_pile } from "../assets/components/mountable_turret.mms"
import { vehicle_respawn_pedestal } from "../assets/components/vehicles/vehicle_respawn_pedestal.mms"
import { ship_input_controller } from "../assets/components/ship_input_controller.mms"
import { shared_sta_launcher } from "../assets/components/weapons/shared_sta_launcher.mms"
import { sta_ammo_cabinet } from "../assets/components/sta_ammo_cabinet.mms"
import { on_sta_round_detonated, share_sta_round_arming } from "../assets/components/projectiles/sta_rocket_ammo.mms"
import { bullet_magazine } from "../assets/components/weapons/bullet_magazine.mms"
import { plasma_rifle } from "../assets/components/weapons/plasma_rifle.mms"
import { plasma_rifle_ammo } from "../assets/components/weapons/plasma_rifle_ammo.mms"
import { ship_machine_pistol, apply_machine_pistol_impact } from "../assets/components/weapons/ship_machine_pistol.mms"
import { sakura_mitten_squad } from "../assets/components/targets/sakura_mitten_squad.mms"
import { button } from "../assets/components/button.mms"

// Minimal Town: Sakura Twilight (sakura-twilight-simpler.mms) cut down to the
// main building and two in the row, with no gohei, washroom or pool hall. The
// main roof's ramp is steeper and meets the road sooner. The Mitten base stands
// further out, beside a cross road that meets the main road from the north;
// the walkway (with its wall) still runs over the main road between the roofs. A pickup with a
// plasma turret parks on each roof facing its way down (the main roof's ramp;
// the Mitten base's ramp; the row's west building toward the base), plus the
// Mittens' own truck in front of their base. Plasma rifles with spare cells
// stand on the main roof and by the street launcher. Both peers load this.
//
// Opaque depth buckets: avatars, the truck and the pistols draw first
// ("near"), buildings next ("middle"), then the road and ground ("far"), so
// close occluders fill depth before the large surfaces behind them.
//
//   MITTENS_MULTIPLAYER_ROLE=host   MITTENS_MULTIPLAYER_NAME=rei cargo run --release -- load examples/minimal-town.mms
//   MITTENS_MULTIPLAYER_ROLE=client MITTENS_MULTIPLAYER_NAME=dan cargo run --release -- load examples/minimal-town.mms
//
// Across machines: the host binds 0.0.0.0:7010 by default; the client sets
// MITTENS_MULTIPLAYER_ADDR=<host-ip>:7010 (numeric address, UDP port open on the host).
// Desktop: WASD + right-drag to move/look. XR: sticks move, B jumps,
// Equip one STA rocket on each thigh to unlock flight. Double-tap B to
// toggle it, then hold B/A to rise/descend. Removing either rocket ends flight.
// Use Third person camera in Humanoid, V on desktop, or Y on the left XR controller.
// Pistol hits take 10% health and rocket splash takes 50%. At zero health
// you're let out of any seat or truck bed and put back on your spawn spot on
// the main rooftop; choose an avatar from its Panels dock to heal (a fresh
// avatar) and fire again.
// Grab and release a cyan shield pickup to wear it (two on the main roof, one
// on the west row roof, one down the road toward the radio tower). It drops
// at zero health.
// The Panels dock beside the spawn opens the avatar picker and the mirror,
// input, humanoid (avatar settings) and graphics panels; Input switches the
// left stick between strafing and turning. Collapse it from its title bar,
// or grab the title bar into the slot in front of you to carry it along.
// XR-only mode creates no winit window or Camera3D.

// Local voice drives the local avatar's mouth. Stays neutral without a
// microphone. Client side only: mouth and fingers are not sent to peers yet.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }

let net = MultiplayerSession.from_env() {}
net
let grab_rank = 2
if net.is_host() { grab_rank = 1 }

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
// Eye/blink clip timestamps below use seconds converted to beats.
Clock.bpm(120.0)
BGC.rgba(0.68, 0.56, 0.84, 1.0)
RenderGraph {
    EmissivePass {}
    Bloom { intensity(0.65) radius_ndc(0.035) emissive_scale(1.0) half_res(true) }
}
GraphicsSettings.bloom.toggle(false)

// The roof furniture and ramp follow the height of the main building.
let storey_height = 3.2
let roof_height = storey_height
let roof_x = -18.0
let quarter_turn = 1.57079633
let tiles = pool_tile_material("middle", 1.0)
let anime = anime_surface_definition("middle")
let hardware = Material(anime).inputs({
    shade_color = [0.42, 0.43, 0.52]
    shade_strength = 0.6
    shade_threshold = 0.1
    lit_threshold = 1.6
    rim_color = [1.0, 0.84, 0.92]
    rim_strength = 0.22
    rim_power = 4.0
})
let lighting = sakura_twilight_lighting(grab_rank, hardware, true, true)
lighting.world
// On the south side of the main roof, facing back toward the spawn.
T.position(roof_x + 1.3, roof_height, 3.4).rotation(0.0, Math.pi, 0.0) {
    lighting.pedestal
}
// Ground and road: large, mostly covered surfaces drawn last.
let far_anime = anime_surface_definition("far")
fn flat_material(shade_color: any): any {
    return Material(far_anime).inputs({
        shade_color = shade_color
        shade_strength = 0.45
        shade_threshold = 0.1
        lit_threshold = 1.6
        rim_color = [1.0, 1.0, 1.0]
        rim_strength = 0.0
        rim_power = 4.0
    })
}
let ground_material = flat_material([0.24, 0.32, 0.27])
let road_material = flat_material([0.20, 0.20, 0.26])
let white = [0.94, 0.96, 0.97]
let pink = [0.88, 0.65, 0.73]
let blue = [0.64, 0.78, 0.86]

fn box(position: any, size: any, color: any): any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { hardware C.rgba(color[0], color[1], color[2], 1.0) }
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// A larger blossom tree, offset from the stairwell side of each roof.
fn roof_tree(origin: any, height: any): any {
    return T.position(origin[0] + 3.5, origin[1] + height, origin[2] - 2.5).scale(2.2, 2.2, 2.2) {
        sakura_tree(3, 1.15, 0.24)
    }
}

let ramp_entry_z = -0.4
// Each street side (+Z) faces the road from the same 14 x 12 m footprint.
let row_z = -26.0
// The Mitten base, further out than the row: 22 m north of the main roof, its
// east side against the cross road.
let mitten_base = [-2.0, storey_height, -34.0]
let cross_road = { x = mitten_base[0] + 7.0 + 1.5 + 4.5 width = 9.0 }
// West of the walkway, so the gunner stands clear of the deck above.
let pickup_parking = [mitten_base[0] - 4.0, mitten_base[2] + 11.0]
let rooftop = sakura_rooftop_layout(roof_x, mitten_base, -0.23)
let player_roof_exit = { side = 1.0 center = ramp_entry_z width = 5.0
    north = { center = rooftop.player_bridge_x - roof_x width = rooftop.width } }
let npc_roof_exit = {
    south = { center = rooftop.npc_bridge_x - mitten_base[0] width = rooftop.width }
    north = { center = rooftop.ramp_x - mitten_base[0] width = rooftop.width }
}
fn roof_lighting(label: any, x: any, y: any, z: any, corner_x: any): any {
    return T {
        lamp(label + "_lamp", [x + corner_x, y, z - 4.9], 0.0, hardware)
        T.position(x, y + 2.25, z) {
            PL.color(1.0, 0.89, 0.82).intensity(1.35).distance(20.0) { name = label + "_roof_fill" }
        }
    }
}
pool_building_with_stairs("sakura_twilight_main", [roof_x, 0.0, 0.0], [storey_height], 1.0, tiles, pink, player_roof_exit)
roof_tree([roof_x, 0.0, 0.0], roof_height)
roof_lighting("sakura_twilight_main", roof_x, roof_height, 0.0, -5.7)
sakura_rooftop_link(rooftop, tiles)
// A 20 m ramp (Sakura's is 40): steeper, and onto the road sooner.
let main_ramp_run = 20.0
sakura_twilight_street(roof_x, roof_height, ramp_entry_z, ground_material, road_material, hardware, true, null,
    main_ramp_run, [cross_road])

let row = [
    { name = "sakura_twilight_row_0" x = -26.0 z = row_z color = white },
    { name = "sakura_twilight_row_1" x = mitten_base[0] z = mitten_base[2] color = blue },
]
for building in row {
    let origin = [building.x, 0.0, building.z]
    let exits = null
    if building.x == mitten_base[0] { exits = npc_roof_exit }
    pool_building(building.name, origin, 1, 1.0, false, tiles, building.color, true, true, exits)
    roof_tree(origin, storey_height)
    roof_lighting(building.name, building.x, storey_height, building.z, 5.7)
}

// Status board.
let status = Text { "connecting..." C.rgba(0.16, 0.17, 0.22, 1.0) }
T.position(roof_x - 2.6, roof_height + 3.4, -4.30).scale(0.22, 0.22, 0.22) { status }
let roster = { count = 0 }
fn show_status(line: any) {
    let role = "client"
    if net.is_host() { role = "host" }
    status.set_text(net.local_name() + " (" + role + ", peer " + net.peer_id() + ")\nremote players: " + roster.count + "\n" + line)
}



// Whole transforms travel through typed channels; every machine solves its own rigs.
let channel_port = 7011
let remote_port = 7012
if !net.is_host() { channel_port = 7012 remote_port = 7011 }
let socket = UdpSocket.bind("0.0.0.0:" + channel_port) {}
socket
let combat_health = shared_player_health(socket)
combat_health.root
let arena_sounds = arena_audio()
arena_sounds.root
combat_health.bind_damage(arena_sounds.damage)
let pose_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3 }
// Use the imported hood's yellow base color for the combined paint.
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
// their base), then one on each roof facing its way down: yaw -pi/2 faces +X,
// 0 faces -Z. The main roof's truck sits on the ramp's line, its front 0.6 m
// short of the ramp's top; the Mitten base's faces its ramp along the west
// edge; the west row building's faces east toward the base.
let truck_slots = [
    { x = pickup_parking[0] y = -0.23 z = pickup_parking[1] yaw = -Math.pi / 2.0 },
    { x = roof_x + 4.0 y = roof_height z = ramp_entry_z yaw = -Math.pi / 2.0 },
    { x = mitten_base[0] - 5.2 y = storey_height z = mitten_base[2] + 2.8 yaw = 0.0 },
    { x = row[0].x + 1.0 y = storey_height z = row_z - 1.0 yaw = -Math.pi / 2.0 },
]
let pickups = sakura_pickup_fleet(socket, grab_rank, mounts, -0.23, true, pickup_parking,
    { bed_cargo = truck_cargo slots = truck_slots })
pickups.root
// Moved off the truck's line, beside the Mitten pedestals.
T.position(roof_x + 4.1, roof_height, 3.4) {
    vehicle_respawn_pedestal(hardware, pickups.respawn)
}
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
pistol_rack("sakura_twilight_main_pistol_rack", 0, roof_x - 2.25, roof_height, -3.25)
pistol_rack("sakura_twilight_row_pistol_rack", 3, row[1].x - 1.9, storey_height, row[1].z + 3.8)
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
weapon_stand(roof_x + 1.55, launcher.root)
// Red and silver rounds each fill their own small two-shelf cabinet; the
// pair stands side by side.
fn ammo_cabinets(label: any): any {
    return T {
        name = label
        T.position(-0.49, 0.0, 0.0) { sta_ammo_cabinet(label + "_red", { shelves = 2 fast = false }) }
        T.position(0.49, 0.0, 0.0) { sta_ammo_cabinet(label + "_silver", { shelves = 2 fast = true }) }
    }
}
T.position(roof_x + 2.65, roof_height, -4.15) {
    ammo_cabinets("twilight_sta_ammo_cabinet")
}
T.position(row[1].x - 1.4, storey_height, row[1].z + 1.3) {
    T.position(0.0, 1.04, 0.0) { street_launcher.root }
    box([0.0, 0.48, 0.0], [0.55, 0.96, 0.55], pink)
    T.position(-1.8, 0.0, -0.4) { ammo_cabinets("sakura_twilight_row_sta_ammo_cabinet") }
}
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
    return T.position(position[0], position[1], position[2]) {
        name = label
        box([0.0, 0.48, 0.0], [1.0, 0.96, 0.55], pink)
        T.position(-0.2, 1.04, 0.0) { rifle.root }
        T.position(0.25, 0.98, -0.1) { plasma_rifle_ammo(label + "_cell_1") }
        T.position(0.38, 0.98, 0.1) { plasma_rifle_ammo(label + "_cell_2") }
    }
}
// Between the pistol rack and the launcher, and beside the street launcher.
rifle_stand("minimal_town_rifle_stand", [roof_x, roof_height, -3.1], rifles[0])
rifle_stand("minimal_town_row_rifle_stand", [row[1].x + 1.0, storey_height, row[1].z + 1.3], rifles[1])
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

let local_avatar = client_avatar
let remote_avatar = host_avatar
if net.is_host() { local_avatar = host_avatar remote_avatar = client_avatar }
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = local_avatar use_xr = use_xr use_desktop = use_desktop
    camera_far = 250.0 third_person = start_in_third_person voice_level = voice_level mouth_tuning = mouth_tuning
    opaque_bucket = "near" show_health = true shield_mount = true
})
// The peer's player is built when they join and removed when they leave, so
// a solo session loads one avatar. What outlives it (the shield mount, the
// NPC's aim, the death burst) uses this anchor, which rides the peer's shield
// mount while they are here.
let remote_anchor = T { name = "sakura_twilight_remote_anchor" }
let remote_parking = T { name = "sakura_twilight_remote_parking" remote_anchor }
remote_parking
let remote_scene = T { name = "sakura_twilight_remote_player" }
remote_scene
let peer = { player = null }
let no_health_bar = { set_health = fn(value) {} }
combat_health.bind(local.health, no_health_bar, null)
// Dying leaves the local player lying where they fell for 30 s, unable to
// move (downed.mms, which also releases any seat). Then they get up back at
// their spawn on the main rooftop, by the dock, with full health; choosing an
// avatar also restores health. The peer sees the move through the replicated
// root. The lying body itself isn't replicated yet: the peer sees the head go
// down with the body hanging from it.
// Animation lengths are in beats: 2 per second at 120 bpm.
let RESPAWN_BEATS = 30.0 * 2.0
let respawn = { at = null }
let respawn_events = T { name = "sakura_twilight_respawn_events" }
respawn_events
let respawn_delay = Animation.paused().length(RESPAWN_BEATS) {
    Keyframe.at(0.0) {}
    Keyframe.at(RESPAWN_BEATS) { emit_data(respawn_events, "ReturnToRoof") }
}
respawn_events.attach(respawn_delay)
let player_down = player_down_hooks(local, fn() { return { desktop = query("#local_desktop_locomotion") } })
on(respawn_events, "DataEvent", fn(event) {
    if event != "ReturnToRoof" { return }
    player_down.up()
    if local.velocity { local.velocity.reset() }
    if respawn.at { local.root.update_transform(respawn.at) }
    combat_health.reset()
})
combat_health.bind_death(fn(is_local) {
    let center = remote_anchor
    if is_local { center = local.shield_mount }
    player_death(center.world_trs().translation, 2.0)
    if is_local {
        player_down.down()
        respawn_delay.play()
    }
})
// Shield pickups: two on the main roof, one on the west row roof, and one
// down the road toward the radio tower.
let shields = arena_shields(socket, grab_rank, mounts, local, { root = remote_anchor shield_mount = remote_anchor },
    [[roof_x - 0.85, roof_height + 0.24, -1.35], [roof_x + 0.85, roof_height + 0.24, -1.35],
        [row[0].x + 2.0, storey_height + 0.24, row_z + 2.5], [130.0, 0.8, -15.0]],
    combat_health.can_fire)
shields.root
combat_health.bind_shields(shields)
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
}
if use_xr {
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })
}
// The picker opens from the dock; its status line outlives each opening.
let picker_status = { text = local_avatar + " is active" }
fn report_avatar_status(message: any) {
    picker_status.text = message
    let line = query("#avatar_picker_status")
    if line { line.set_text(message) }
}
fn select_local_avatar(choice: any) {
    local.select_avatar(choice, fn(message, success) {
        if success == true { combat_health.reset() }
        report_avatar_status(message)
    })
}
local.label.set_text(net.local_name())
let spawn_x = -1.5
if !net.is_host() { spawn_x = 1.5 }
// South of the main roof's truck.
let spawn_z = 2.2
local.root.update_transform([roof_x + spawn_x, roof_height, spawn_z])

// The host runs the squad. Both peers can add or remove Mittens from the roof.
let squad = sakura_mitten_squad({
    base = mitten_base parking = pickup_parking ground_y = -0.23 pickups = pickups layout = rooftop
    socket = socket host = net.is_host() health_view = local.health_view on_damage = arena_sounds.damage
    players = [
        { mount = local.shield_mount alive = combat_health.alive hit = combat_health.local_hit },
        { mount = remote_anchor alive = combat_health.remote_alive hit = combat_health.remote_hit },
    ]
})
squad.root
encounter.squad = squad
fn mitten_pedestal(name: any, label: any, x: any, z: any, tint: any, action: any): any {
    let control = button(label, { compact = true background_color = tint color = [0.12, 0.07, 0.15, 1.0] width = 6.6 height = 1.7 })
    let face = T.position(-0.29, 1.17, 0.23).scale(0.086, 0.086, 0.086) {
        name = name + "_control"
        LayoutRoot { available_width(7.0) available_height(2.0) control }
    }
    on(control, "Click", fn(event) { action() })
    let root = T.position(x, roof_height, z).rotation(0.0, Math.pi, 0.0) {
        name = name
        box([0.0, 0.08, 0.0], [0.50, 0.16, 0.48], white)
        box([0.0, 0.58, 0.0], [0.22, 0.84, 0.26], white)
        box([0.0, 1.10, 0.0], [0.65, 0.20, 0.40], white)
        face
    }
    return { root = root control = control }
}
let add_mitten = mitten_pedestal("sakura_twilight_spawn_mitten", "Add Mitten 0/4", roof_x + 2.6, 3.4,
    [0.59, 0.77, 0.57, 1.0], fn() { squad.press(true) })
add_mitten.root
squad.bind_readout(add_mitten.control.query("text"))
mitten_pedestal("sakura_twilight_remove_mitten", "Remove Mitten", roof_x + 3.31, 3.4,
    [0.85, 0.50, 0.55, 1.0], fn() { squad.press(false) }).root
respawn.at = [roof_x + spawn_x, roof_height, spawn_z]
if use_desktop && !use_xr {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() }
        local.root
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
let xr_calibration_file = null
if use_xr {
    xr_calibration_file = XrSettings.floor.default_file()
    XrSettings.floor.set_correction_meters(XrSettings.floor.correction_meters({file = xr_calibration_file}))
}
fn apply_avatar_height() { local.apply_desired_height(report_avatar_status) }
on_global("DataEvent", fn(event) {
    if event == "AvatarSettingsChanged" { apply_avatar_height() }
})
// The dock opens each panel on demand at its world placement. Grab its title
// bar into the slot in front of the player to carry it along.
let dock_panels = T { name = "sakura_twilight_dock_panels" }
dock_panels
let dock_items = {
    avatar = { id = "avatar" label = "Avatar" root_name = "sakura_twilight_avatar_picker"
        position = [roof_x + spawn_x, roof_height + 2.0, -2.2]
        build = fn() {
            let picker = avatar_picker_panel({
                root_name = "sakura_twilight_avatar_picker"
                status = picker_status.text
                choices = [
                    { id = "mitten" label = "Mitten" },
                    { id = "lumae" label = "Lumae" },
                    { id = "miku" label = "Miku" },
                    { id = "succubus" label = "Succubus" },
                ]
                on_select = select_local_avatar
            })
            return T.position(-picker.width / 2.0, 0.0, 0.0) { picker.root }
        } }
    // Keep the back of the rooftop mirror over open air.
    mirror = { id = "mirror" label = "Mirror" root_name = "sakura_twilight_mirror_frame"
        position = [roof_x - 7.6, roof_height + 1.3, 0.0] rotation = [0.0, quarter_turn, 0.0]
        build = fn() { return mirror_panel({ name = "sakura_twilight_mirror" width = 3.0 height = 1.4 quality = 1024 }) } }
    input = { id = "input" label = "Input" root_name = "sakura_twilight_input_settings"
        position = [roof_x + spawn_x + 1.2, roof_height + 2.3, -2.2]
        build = fn() { return input_settings_panel({ root_name = "sakura_twilight_input_settings" }) } }
    humanoid = { id = "humanoid" label = "Humanoid" root_name = "sakura_twilight_avatar_settings"
        position = [roof_x + spawn_x - 4.65, roof_height + 2.3, -2.2]
        build = fn() {
            return avatar_settings_panel({
                root_name = "sakura_twilight_avatar_settings"
                show_xr = use_xr
                calibration_file = xr_calibration_file
                on_height_recommitted = apply_avatar_height
                camera_view = local.camera_view
            })
        } }
    graphics = { id = "graphics" label = "Graphics" root_name = "sakura_twilight_graphics_settings"
        position = [roof_x - 4.6, roof_height + 2.3, -4.8]
        build = fn() { return graphics_settings_panel({ root_name = "sakura_twilight_graphics_settings" }) } }
    editor = { id = "editor" label = "Editor" root_name = "sakura_twilight_editor"
        position = [roof_x + 0.6, roof_height + 2.3, -4.9]
        build = fn() {
            let ui = EditorUI.panels([{ panel = "settings" }])
            let editor = Editor.active()
            return T { name = "sakura_twilight_editor" ui editor }
        } }
}
T.position(roof_x - 2.3, roof_height + 1.6, -1.65) {
    dock({
        root_name = "sakura_twilight_dock"
        mount = dock_panels
        groups = [
            [dock_items.avatar, dock_items.mirror],
            [dock_items.input, dock_items.humanoid, dock_items.graphics],
            [dock_items.editor],
        ]
    })
}
// Right of and in front of the player, turned to face them.
let dock_slot = T.position(0.35, 1.25, -0.45).rotation(0.0, -0.66, 0.0) {
    dock_dropzone({ name = "sakura_twilight_dock_slot" })
}
local.root.attach(dock_slot)
// Grab this cyan cube with the desktop pointer or either XR hand. The latest
// grab/release transition wins; simultaneous claims favor the client in this demo.
let shared_prop = T.position(roof_x, roof_height + 1.1, 0.0) {
    name = "shared_prop"
    Grabbable.to_hand(true) {}
    T.scale(0.25, 0.25, 0.25) {
        R.cube() { C.rgba(0.12, 0.85, 0.95, 1.0) Raycastable.enabled() }
    }
}
let shared = shared_grabbable({ socket = socket name = "arena.prop.1" target = shared_prop rank = grab_rank mounts = mounts })
shared.root
let shared_objects = [shared, launcher, street_launcher, rifles[0], rifles[1]]
fn bind_local_item(item: any) {
    if use_desktop { item.bind_pointer(query("[name='local_desktop_pointer']")) }
    if use_xr {
        item.bind_pointer(query("[name='local_left_pointer']"))
        item.bind_pointer(query("[name='local_right_pointer']"))
    }
}
for item in shared_objects { bind_local_item(item) }
for item in pistols { bind_local_item(item) }
bind_local_item(shields)
if use_desktop { local.watch_pointer(query("[name='local_desktop_pointer']"), "desktop") }
if use_xr {
    local.watch_pointer(query("[name='local_left_pointer']"), "left")
    local.watch_pointer(query("[name='local_right_pointer']"), "right")
}
let links = { root = null head = null left = null right = null blink_left = null blink_right = null left_valid = null right_valid = null avatar = null height = null flight = null }
let channel_state = { ticks = 0.0 send_elapsed = 0.0 sent_avatar = null avatar_repeats = 0 sent_height = -1.0 height_repeats = 0
    sent_flight = null flight_repeats = 0 flight_elapsed = 0.0 }
let connection = { root = null avatar_group = null address = null peer_avatar = null
    avatar_retry = null avatar_retry_elapsed = 0.0 avatar_retries = 0 }
let xr_gamepad = query("#local_xr_locomotion")
if xr_gamepad { require_leg_rockets_for_flight(local.root, xr_gamepad, local.health) }
let hand_curls = controller_hand_curls({
    socket = socket xr = use_xr input = xr_gamepad
    left_driver = local.left_driver right_driver = local.right_driver
})
let channel_groups = T { name = "channel_groups" }
channel_groups

fn publish(name: any, address: any, kind: any): any {
    let channel = socket.publish(name).to(address).type(kind)
    connection.root.attach(channel)
    return channel
}
fn receive_transform(group: any, name: any, address: any, target: any, space: any) {
    let channel = socket.subscribe(name).from(address).type(pose_type)
    let configured = channel.bind_transform(target, { space = space })
    group.attach(configured)
}

fn bind_peer_avatar(head: any, model: any, choice: any) {
    if !connection.root { return }
    hand_curls.bind_model(model, choice)
    if connection.avatar_group { connection.avatar_group.remove_subtree() }
    let group = T { name = "peer_avatar_channels" }
    connection.root.attach(group)
    connection.avatar_group = group
    let address = connection.address
    receive_transform(group, "head", address, head, "local")
    if choice != "miku" {
        let blink_left = socket.subscribe("blink.left").from(address).type(f32)
        group.attach(blink_left.bind_morph(model, "left_eye_blink"))
        let blink_right = socket.subscribe("blink.right").from(address).type(f32)
        group.attach(blink_right.bind_morph(model, "right_eye_blink"))
    }
}
fn make_remote(name: any): any {
    if peer.player { return peer.player }
    let remote = make_rooftop_player({
        prefix = "remote" local_player = false avatar = remote_avatar use_xr = use_xr use_desktop = use_desktop
        opaque_bucket = "near" show_health = true health_view = local.health_view shield_mount = true
    })
    remote.root.update_transform([roof_x - spawn_x, roof_height, spawn_z])
    remote.on_avatar_changed(bind_peer_avatar)
    remote.shield_mount.attach(remote_anchor)
    remote_anchor.trs({ translation = [0.0, 0.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
    remote_scene.attach(remote.root)
    combat_health.bind(local.health, remote.health, remote.hit_zone)
    peer.player = remote
    return remote
}
fn remove_remote() {
    let remote = peer.player
    if !remote { return }
    peer.player = null
    // Keep the anchor: shields and the NPC's aim hold it.
    remote_parking.attach(remote_anchor)
    combat_health.bind(local.health, no_health_bar, null)
    remote.dispose()
    remote.root.remove_subtree()
}

// Avatar choices are events: each peer sends its choice when the other joins
// and when it switches, nothing in between. A failed or timed-out load keeps
// the current remote avatar and retries the same choice locally, since no
// further sample will arrive until the peer switches again.
let avatar_retry_delay = 2.0
let avatar_retry_limit = 3
fn receive_avatar_status(message: any, success: any) {
    if success != false || connection.avatar_retries >= avatar_retry_limit { return }
    connection.avatar_retries = connection.avatar_retries + 1
    connection.avatar_retry = connection.peer_avatar
    connection.avatar_retry_elapsed = 0.0
}

on(net, "MultiplayerConnected", fn(event) { show_status("connected; waiting for typed channels") })
on(net, "MultiplayerPeerJoined", fn(event) {
    let ip = net.peer_ip(event.peer_id)
    if !ip { return }
    let remote = make_remote(event.name)
    remote.label.set_text(event.name)
    if connection.root { pickups.disconnect() connection.root.remove_subtree() }
    let group = T { name = "peer_channels" }
    channel_groups.attach(group)
    connection.root = group
    let address = ip + ":" + remote_port
    connection.address = address
    connection.avatar_group = null
    connection.peer_avatar = null
    connection.avatar_retry = null
    connection.avatar_retries = 0
    channel_state.sent_avatar = null
    channel_state.sent_height = -1.0
    channel_state.sent_flight = null
    combat_health.connect(group, address)
    shields.connect(group, address)
    round_arming.connect(group, address)
    for item in shared_objects { item.connect(group, address) }
    for item in pistols { item.connect(group, address) }
    pistol_impacts.connect(group, address)
    squad.connect(group, address)
    pickups.connect(group, address)
    hand_curls.connect(group, address)
    lighting.connect(socket, group, address)
    links.root = publish("root", address, pose_type)
    links.head = publish("head", address, pose_type)
    links.left = publish("left-hand", address, pose_type)
    links.right = publish("right-hand", address, pose_type)
    links.blink_left = publish("blink.left", address, f32)
    links.blink_right = publish("blink.right", address, f32)
    links.left_valid = publish("left-hand.valid", address, f32)
    links.right_valid = publish("right-hand.valid", address, f32)
    links.avatar = publish("avatar", address, str)
    links.height = publish("avatar.height", address, f32)
    let height_channel = socket.subscribe("avatar.height").from(address).type(f32)
    group.attach(height_channel)
    on(height_channel, "UdpSample", fn(sample) {
        // Zero means the model's default height.
        let height = null
        if sample.value > 0.0 { height = sample.value }
        remote.set_remote_height(height, receive_avatar_status)
    })
    links.flight = publish("avatar.flight", address, f32)
    let flight_channel = socket.subscribe("avatar.flight").from(address).type(f32)
    group.attach(flight_channel)
    on(flight_channel, "UdpSample", fn(sample) { remote.set_remote_flying(sample.value > 0.5) })
    let avatar_channel = socket.subscribe("avatar").from(address).type(str)
    group.attach(avatar_channel)
    on(avatar_channel, "UdpSample", fn(sample) {
        // Each choice arrives as a short burst; apply it once.
        if sample.value == connection.peer_avatar { return }
        connection.peer_avatar = sample.value
        connection.avatar_retry = null
        connection.avatar_retries = 0
        remote.select_avatar(sample.value, receive_avatar_status)
    })
    receive_transform(group, "root", address, remote.root, "world")
    receive_transform(group, "left-hand", address, remote.left, "local")
    receive_transform(group, "right-hand", address, remote.right, "local")
    let left_valid = socket.subscribe("left-hand.valid").from(address).type(f32)
    connection.root.attach(left_valid)
    on(left_valid, "UdpSample", fn(sample) { remote.left_driver.set_pose_valid(sample.value > 0.5) })
    let right_valid = socket.subscribe("right-hand.valid").from(address).type(f32)
    connection.root.attach(right_valid)
    on(right_valid, "UdpSample", fn(sample) { remote.right_driver.set_pose_valid(sample.value > 0.5) })
    remote.bind_avatar()
    roster.count = 1
    show_status(event.name + " joined; typed pose and face channels")
})
on(net, "MultiplayerPeerLeft", fn(event) {
    combat_health.disconnect()
    shields.disconnect()
    round_arming.disconnect()
    for item in shared_objects { item.disconnect() }
    for item in pistols { item.disconnect() }
    pistol_impacts.disconnect()
    squad.disconnect()
    pickups.disconnect()
    hand_curls.disconnect()
    lighting.disconnect()
    connection.avatar_retry = null
    if connection.root { connection.root.remove_subtree() connection.root = null }
    links.root = null
    links.avatar = null
    links.height = null
    links.flight = null
    remove_remote()
    roster.count = 0
    show_status(event.name + " left")
})
on(net, "MultiplayerError", fn(event) { show_status("session " + event.phase + ": " + event.message) })
on_global("UdpState", fn(event) { if event.message != "" { show_status("channel: " + event.message) } })
on_global("FrameTick", fn(event) {
    channel_state.ticks = channel_state.ticks + event.dt_sec
    if !use_xr {
        // Scripted hand targets exercise receiving-side arm IK without tracking hardware.
        local.left_driver.set_pose_valid(true)
        local.right_driver.set_pose_valid(true)
        let wave = Math.sin(channel_state.ticks * 2.0) * 0.15
        local.left.update_transform([-0.35, -0.35 + wave, -0.25])
        local.right.update_transform([0.35, -0.35 - wave, -0.25])
    }
    if connection.avatar_retry {
        connection.avatar_retry_elapsed = connection.avatar_retry_elapsed + event.dt_sec
        if connection.avatar_retry_elapsed >= avatar_retry_delay {
            let retry_choice = connection.avatar_retry
            connection.avatar_retry = null
            if peer.player { peer.player.select_avatar(retry_choice, receive_avatar_status) }
        }
    }
    channel_state.send_elapsed = channel_state.send_elapsed + event.dt_sec
    if channel_state.send_elapsed < 0.05 { return }
    hand_curls.tick(channel_state.send_elapsed)
    pickups.tick(channel_state.send_elapsed)
    squad.tick(channel_state.send_elapsed)
    channel_state.flight_elapsed = channel_state.flight_elapsed + channel_state.send_elapsed
    lighting.send()
    channel_state.send_elapsed = 0.0
    // A switch (or a join, which clears sent_avatar) starts a short burst so
    // one lost packet cannot drop the event. Repeats wait for the channel.
    let choice = local.avatar_id()
    if choice != channel_state.sent_avatar {
        channel_state.sent_avatar = choice
        channel_state.avatar_repeats = 4
    }
    // Height changes go out in the same short bursts as avatar choices.
    let height = local.desired_height()
    if height != channel_state.sent_height {
        channel_state.sent_height = height
        channel_state.height_repeats = 4
    }
    if channel_state.height_repeats > 0 && links.height && links.height.ready() {
        let sample = 0.0
        if height != null { sample = height }
        links.height.write(sample)
        channel_state.height_repeats = channel_state.height_repeats - 1
    }
    if channel_state.avatar_repeats > 0 && links.avatar && links.avatar.ready() {
        links.avatar.write(choice)
        channel_state.avatar_repeats = channel_state.avatar_repeats - 1
    }
    if links.flight {
        let flying = local.flying()
        if flying != channel_state.sent_flight {
            channel_state.sent_flight = flying
            channel_state.flight_repeats = 4
        }
        if links.flight.ready() && (channel_state.flight_repeats > 0 || channel_state.flight_elapsed >= 1.0) {
            let sample = 0.0
            if flying { sample = 1.0 }
            links.flight.write(sample)
            channel_state.flight_elapsed = 0.0
            if channel_state.flight_repeats > 0 {
                channel_state.flight_repeats = channel_state.flight_repeats - 1
            }
        }
    }
    if links.root && links.root.ready() {
        links.root.write(local.root.world_trs())
        if links.head.ready() { links.head.write(local.head_pose()) }
        if links.left.ready() { links.left.write(local.left.trs()) }
        if links.right.ready() { links.right.write(local.right.trs()) }
        if links.blink_left.ready() { links.blink_left.write(local.blink("left_eye_blink")) }
        if links.blink_right.ready() { links.blink_right.write(local.blink("right_eye_blink")) }
        let left_tracked = 0.0
        let right_tracked = 0.0
        if local.left_driver.pose_valid() { left_tracked = 1.0 }
        if local.right_driver.pose_valid() { right_tracked = 1.0 }
        if links.left_valid.ready() { links.left_valid.write(left_tracked) }
        if links.right_valid.ready() { links.right_valid.write(right_tracked) }
    }
})

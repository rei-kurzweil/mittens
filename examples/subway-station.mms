// View flags: XR by default. Launch with MITTENS_VIEW=desktop for a desktop
// window (mouse look with pointer lock), or MITTENS_VIEW=xr.
let use_xr = true
let use_desktop = false
let requested_view = Env.get("MITTENS_VIEW")
if requested_view == "desktop" || requested_view == "flat" {
    use_xr = false
    use_desktop = true
} else if requested_view == "xr" || requested_view == "vr" {
    use_xr = true
    use_desktop = false
}
let chosen_view = "xr"
if use_desktop { chosen_view = "desktop" }
print("[subway-station] MITTENS_VIEW='" + requested_view + "', running " + chosen_view)

// Subway Station: a subway train shuttles along a line through a grassy
// mountain: out of the west portal it turns west for a while, out of the east
// portal east much further, past three pool buildings and parked pickups, on
// a long grass terrace. You start on the lower station's platform, under the
// mountain; the train stops there each way (12 s) and waits at each end,
// and you can walk into a car through its open doorways and ride it (step
// out at the platform). Behind the platform a stairwell (two flights and a
// landing) climbs to the upper station, deeper in the mountain, whose
// straight line crosses above and dead-ends in its tunnel both ways; a car
// stands at its platform. From the upper platform a corridor leads to the
// security room, whose monitors show snapshots from ceiling cameras round the
// stations (Capture on a monitor's keyboard; Camera picks which) and whose
// scope lets you look through one live and fire its gun (head to the
// eyepiece, trigger to fire; pull back or grip to leave). In each portal,
// soft glow splats stand for the bright outside seen from the tunnel, fading
// as you come out. Going in, what's outside is removed; coming out, what's
// inside is (see LOAD_EVERYTHING).
// Outside: a pastel blue sky, faintly iridescent round its pale, nearly
// white sun (pastel-sky.frag), lit clouds, a
// hill to the west on the plain below the terrace, and blossom trees.
//
//   cargo run --release -- load examples/subway-station.mms
//
// The map: assets/components/towns/subway_loop_layout.mms (plan),
// subway_loop_terrain.mms and subway_loop_stations.mms; the train:
// assets/components/trains/subway_loop_train.mms and subway_car.mms.
// Two players: host with the usual session environment; the peer joins and
// sees the same train, pickups and control room (doors, turrets, monitors,
// captures: the host decides them). What's loaded is each player's own.
//
// Desktop: WASD + right-drag, V toggles the camera view. XR: sticks move,
// Y toggles the camera view.

import { f32, vec3 } from "types"
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { anime_surface_definition } from "../assets/components/materials/anime_surface.mms"
import { gaussian_glow_material, glow_point } from "../assets/components/materials/glow_splat.mms"
import { sky_cloud_banks } from "../assets/components/backgrounds/clouds.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"
import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
import { subway_loop_terrain } from "../assets/components/towns/subway_loop_terrain.mms"
import { subway_loop_stations } from "../assets/components/towns/subway_loop_stations.mms"
import { subway_loop_train } from "../assets/components/trains/subway_loop_train.mms"
import { subway_portal_view } from "../assets/components/towns/subway_portal_view.mms"
import { subway_loop_security } from "../assets/components/towns/subway_loop_security.mms"
import { subway_loop_boiler_room } from "../assets/components/towns/subway_loop_boiler_room.mms"
import { subway_security_vent } from "../assets/components/towns/subway_security_vent.mms"
import { room_graph, room_box } from "../assets/components/room_graph.mms"
import { room_graph_map } from "../assets/components/room_graph_map.mms"
import { ship_input_controller } from "../assets/components/ship_input_controller.mms"
import { sakura_pickup_fleet } from "../assets/components/vehicles/sakura_pickup_fleet.mms"
import { peer_players } from "../assets/components/network/peer_players.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
import { subway_loop_roads } from "../assets/components/towns/subway_loop_roads.mms"
import { subway_back_line } from "../assets/components/towns/subway_back_line.mms"
import { subway_spawn_armory } from "../assets/components/towns/subway_spawn_armory.mms"
import { subway_mitten_raiders } from "../assets/components/towns/subway_mitten_raiders.mms"
import { shared_player_health } from "../assets/components/network/shared_player_health.mms"
import { player_death } from "../assets/components/player_death.mms"
import { player_down_hooks } from "../assets/components/characters/downed.mms"
import { shared_impact } from "../assets/components/network/shared_impact.mms"
import { mountable_turret } from "../assets/components/mountable_turret.mms"
import { rocket_explosion } from "../assets/components/projectiles/rocket_explosion.mms"
import { on_sta_round_detonated } from "../assets/components/projectiles/sta_rocket_ammo.mms"
import { shared_mounts } from "../assets/components/network/shared_mounts.mms"
import { shared_grabbable } from "../assets/components/network/shared_grabbable.mms"
import { arena_shields } from "../assets/components/network/arena_shields.mms"
import { xr_fps_readout } from "../assets/components/xr_fps_readout.mms"
import { require_leg_rockets_for_flight } from "../assets/components/characters/rocket_flight_equipment.mms"
import { small_truck } from "../assets/components/vehicles/small_truck.mms"

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
Clock.bpm(120.0)
BGC.rgba(0.50, 0.66, 0.91, 1.0)

// The sun, about 35 degrees up in the south-east, ahead of the portals.
let SUN = [0.36, 0.57, 0.74]

// Sky (pastel-sky.frag, Bliss's gradient and sun): a soft pastel blue,
// deepest overhead, a pale sun with a neutral glow, and faint neon
// discolourations drifting round it (tint) over a thin iridescent sheen.
// All colours are linear; the ocean's reflection uses the same ones.
let SKY_ZENITH = [0.38, 0.56, 0.88]
let SKY_HORIZON = [0.80, 0.87, 0.97]
let SUN_COLOR = [1.0, 0.99, 0.975]
let sky_definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/pastel-sky.frag")
    .inputs({
        zenith_color: vec3, zenith_power: f32, horizon_color: vec3, haze_width: f32,
        ground_color: vec3, sun_radius: f32, sun_direction: vec3, sun_strength: f32,
        glow_color: vec3, glow_strength: f32, sun_color: vec3, glow_width: f32,
        time_seconds: f32, tint_strength: f32, sheen_strength: f32, tint_reach: f32
    })
let sky = Material(sky_definition).inputs({
    zenith_color = SKY_ZENITH, zenith_power = 1.3,
    horizon_color = SKY_HORIZON, haze_width = 0.08,
    ground_color = [0.42, 0.55, 0.44], sun_radius = 0.03,
    sun_direction = SUN, sun_strength = 1.1,
    glow_color = [0.97, 0.97, 0.98], glow_strength = 0.45,
    sun_color = SUN_COLOR, glow_width = 1.0,
    time_seconds = 0.0, tint_strength = 0.07, sheen_strength = 0.08, tint_reach = 0.6
})
// The tints drift slowly: a tenth of a second per step is smooth enough.
let sky_clock = { time = 0.0 step = 0.0 }
on_global("FrameTick", fn(event) {
    sky_clock.time = sky_clock.time + event.dt_sec
    sky_clock.step = sky_clock.step + event.dt_sec
    if sky_clock.step < 0.1 { return }
    sky_clock.step = 0.0
    sky.set_input("time_seconds", sky_clock.time)
})
// Clouds: solid, white with a slightly blue shade on the side away from the sun.
let cloud_material = Material(anime_surface_definition("far")).inputs({
    shade_color = [0.72, 0.80, 0.98]
    shade_strength = 0.55
    shade_threshold = 0.1
    lit_threshold = 1.2
    rim_color = [1.0, 1.0, 1.0]
    rim_strength = 0.25
    rim_power = 3.0
})
// Drawn only while the outside can be seen (apply_loading).
let sky_view = T {
    name = "subway_sky_view"
    Raycastable.disabled()
    Selectable.off()
    BG {
        name = "subway_sky"
        T.scale(160.0, 160.0, 160.0) { R.sphere() { name = "subway_sky_surface" sky } }
    }
    BG.occlusion_and_lighting() {
        name = "subway_clouds"
        sky_cloud_banks([
            [-50.0, 26.0, 70.0, 4.4, 0.40, 5],
            [42.0, 30.0, 86.0, 4.0, -0.30, 5],
            [90.0, 24.0, 10.0, 3.6, 1.10, 3],
            [-70.0, 28.0, -40.0, 4.2, -0.90, 5],
            [10.0, 32.0, -95.0, 3.8, 0.70, 3],
        ], [0.96, 0.97, 1.0], cloud_material).root
    }
}
sky_view

// Low ambient keeps the tunnels dark away from their lights.
AL.rgb(0.30, 0.34, 0.42)
T.position(SUN[0], SUN[1], SUN[2]) { DL.color(1.0, 0.98, 0.95).intensity(1.6) }
T.position(-0.5, 0.4, -0.6) { DL.color(0.62, 0.74, 1.0).intensity(0.35) }

let layout = subway_loop_layout()
let terrain = subway_loop_terrain(layout)
terrain.root
// The train starts at the platform; it shuttles end to end.
// Two players: the host runs the train and the pickups; the peer follows.
// Each machine sends its own player; channels go over one UDP socket.
let net = MultiplayerSession.from_env() {}
net
let grab_rank = 2
if net.is_host() { grab_rank = 1 }
let channel_port = 7011
let remote_port = 7012
if !net.is_host() { channel_port = 7012 remote_port = 7011 }
let socket = UdpSocket.bind("0.0.0.0:" + channel_port) {}
socket
// Any channel or socket that fails (a limit, a schema mismatch) says so once.
on_global("UdpState", fn(event) { if event.message != "" { print("[subway-station] channel: " + event.message) } })

let train = subway_loop_train({ name = "subway_train" layout = layout socket = socket host = net.is_host() })
train.root
// The control room's state (doors, turrets, monitors, captures), kept here
// since the security wing comes and goes with the inside of the mountain;
// the host decides it, the other player follows.
let control = subway_control_state({
    socket = socket host = net.is_host()
    // The stairwell's door (the way up to the upper station from below)
    // stays shut until pressed again; the corridor's shuts for 30 s.
    doors = [{ timed = false }, { timed = false }] cameras = 4 monitors = 3
})
control.root

// The outside, seen from the tunnel: soft glow splats filling each portal,
// all one material whose intensity follows how far into the tunnel you are.
// Their colours come from a bake of the actual view out of each portal
// (subway_portal_view.mms, written by bake_subway_portal_views in
// src/engine/graphics/vulkano_subway_portal_bake.rs); until it's baked, they
// are scattered sky, grass, blossom and sunlit colours.
let PORTAL_SPLATS = 110
let PORTAL_GLOW = 1.2
// The portals' dark films (below); the bake turns them off.
let PORTAL_FILMS = true
let PORTAL_ALPHA = 0.35
fn hash01(seed) {
    let x = Math.sin(seed * 12.9898 + 78.233) * 43758.5453
    return x - Math.floor(x)
}
fn portal_splat_color(seed, height) {
    let pick = hash01(seed + 5.0)
    if pick < 0.12 { return [1.0, 0.72, 0.82, 0.3] }
    if height > 0.42 {
        if pick < 0.2 { return [1.0, 0.86, 0.52, 0.3] }
        let pale = hash01(seed + 7.0)
        return [0.55 + 0.4 * pale, 0.75 + 0.22 * pale, 1.0, 0.3]
    }
    let shade = hash01(seed + 9.0)
    return [0.36 + 0.14 * shade, 0.80 + 0.12 * shade, 0.30, 0.3]
}
let portal_glow = gaussian_glow_material(PORTAL_GLOW)
let tunnel = layout.tunnel
// Each half circle leaves the cliff here, heading straight out.
let portal_x = layout.straight_half + layout.curve_radius
let portal_view = subway_portal_view()
let portal_children = []
if portal_view.baked {
    for view in [portal_view.east, portal_view.west] {
        for splat in view {
            // Bind with let: a component written inline as an argument stays unbuilt.
            let one = T.position(splat[0], splat[1], splat[2]) {
                glow_point(splat[3], [splat[4], splat[5], splat[6], PORTAL_ALPHA])
            }
            portal_children.push(one)
        }
    }
} else {
    for side in [-1.0, 1.0] {
        for i in range(PORTAL_SPLATS) {
            let seed = i * 3.1 + side * 977.0
            let height = hash01(seed + 1.0)
            let x = side * portal_x + (hash01(seed + 2.0) - 0.5) * (2.0 * tunnel.half_width - 1.4)
            let y = 0.6 + height * (tunnel.height - 1.2)
            let z = -1.4 - hash01(seed + 3.0) * 2.0
            let one = T.position(x, y, z) {
                glow_point(0.9 + 1.2 * hash01(seed + 4.0), portal_splat_color(seed, height))
            }
            portal_children.push(one)
        }
    }
}
let portal_splats = T {
    name = "subway_portal_splats"
    Raycastable.disabled()
    portal_glow
    for child in portal_children { child }
}
portal_splats
// The upper line's back portal (out of the mountain onto the coast): its
// own splats and glow, faded by how far inside its tunnel you are. Only once
// baked (older bakes have no back view).
let back_glow = gaussian_glow_material(PORTAL_GLOW)
let back_children = []
if portal_view.baked && portal_view["back"] {
    for splat in portal_view.back {
        let one = T.position(splat[0], splat[1], splat[2]) {
            glow_point(splat[3], [splat[4], splat[5], splat[6], PORTAL_ALPHA])
        }
        back_children.push(one)
    }
}
let back_splats = T {
    name = "subway_back_portal_splats"
    Raycastable.disabled()
    back_glow
    for child in back_children { child }
}
back_splats

// The player: XR or desktop by the flags above, with voice driving the
// avatar's mouth, eye tracking when available, and the avatar's spring bones.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 420.0 voice_level = voice_level mouth_tuning = mouth_tuning opaque_bucket = "near"
    // The HUD: the health bar, and the XR FPS beside it.
    show_health = true hud_extra = xr_fps_readout([0.24, 0.0215, 0.0]) shield_mount = true
})
local.label.set_text(net.local_name())
// On the lower platform, west of the stairwell's door (the peer a little
// further east).
let spawn = [-10.0, layout.platform.top, layout.platform.edge_z - 4.0]
let peer_spawn = [-6.0, layout.platform.top, layout.platform.edge_z - 4.0]
if !net.is_host() {
    spawn = peer_spawn
    peer_spawn = [-10.0, layout.platform.top, layout.platform.edge_z - 4.0]
}
local.root.update_transform(spawn)
if use_desktop && !use_xr {
    // WASD moves (Shift runs), the mouse turns: Input drives the nearest
    // Transform under it, the player's root, through its gravity and
    // velocity, which keep it on the floor. The root only turns; looking up
    // and down pitches the head target, as XR's headset does, so the body
    // stays upright on its feet.
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
        local.locomotion
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
    // Mouse look without holding a button: Escape frees the pointer, a left
    // click in the window takes it again.
    PointerLock.new() { name = "subway_pointer_lock" }
}
// Y toggles your camera view, except while the security room's headset
// has you in a camera or drone: there Y (like B) brings you back.
let headset_ref = { headset = null }
if use_xr {
    on_global("XrButtonDown", fn(event) {
        if event.control != "ButtonY" { return }
        if headset_ref.headset && headset_ref.headset.viewing() { return }
        local.toggle_camera_view()
    })
}
fall_respawn("subway_fall_respawn", { min_x = -200.0 max_x = 340.0 min_z = 10.0 max_z = 65.0 }, layout.plain_y, 6.0)

// The security wing off the upper station: a corridor, a stairwell back
// down, the security room (monitors showing captures from ceiling cameras
// round the stations, and a viewing scope), and a washroom built when you
// first come near it.
// Driving the parked pickups outside: two along the long east run, shared
// with the peer (the host owns them until someone drives), always loaded.
// By the spawn, against the platform's back wall under its baggage sign:
// pistols, plasma rifles and STA rounds (rounds on both thighs let you fly),
// shared with the other player.
// Combat health, as Minimal Town's: each player owns their own health and
// reports damage done to the other. Dying leaves you down for 30 s, then you
// get up at the spawn with full health.
let combat_health = shared_player_health(socket)
combat_health.root
let no_health_bar = { set_health = fn(value) {} }
combat_health.bind(local.health, no_health_bar, null)
let RESPAWN_BEATS = 30.0 * 2.0
let respawn_events = T { name = "subway_respawn_events" }
respawn_events
let respawn_delay = Animation.paused().length(RESPAWN_BEATS) {
    Keyframe.at(0.0) {}
    Keyframe.at(RESPAWN_BEATS) { emit_data(respawn_events, "ReturnToSpawn") }
}
respawn_events.attach(respawn_delay)
let player_down = player_down_hooks(local, fn() { return { desktop = query("#local_desktop_locomotion") } })
on(respawn_events, "DataEvent", fn(event) {
    if event != "ReturnToSpawn" { return }
    player_down.up()
    if local.velocity { local.velocity.reset() }
    local.root.update_transform(spawn)
    combat_health.reset()
})
let remote_center = { player = null }
combat_health.bind_death(fn(is_local) {
    let center = local.head
    if !is_local && remote_center.player { center = remote_center.player.head }
    if center { player_death(center.world_trs().translation, 2.0) }
    if is_local {
        player_down.down()
        respawn_delay.play()
    }
})

// The security wing, once built below (for camera damage and raiders' targets).
let threat_sources = { security = null }
// Rockets that burst near a security camera damage it: a whole rocket's
// worth within 1.5 m, less out to 3 m. The host counts (control state),
// every explosion reaching it from either player's launcher.
// Hits that may land on a raider, filled in once the raiders exist (below).
let raider_hits = { pistol_hit = fn(hit) {} plasma_hit = fn(hit) {} rocket_splash = fn(point) {} }
fn rocket_exploded(point) {
    raider_hits.rocket_splash(point)
    if !threat_sources.security { return }
    let cameras = threat_sources.security.cameras
    for c in range(len(cameras)) {
        let at = cameras[c].root.world_trs().translation
        let d = [at[0] - point[0], at[1] - point[1], at[2] - point[2]]
        let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        if distance < 3.0 {
            control.damage_camera(c, Math.clamp((3.0 - distance) / 1.5, 0.0, 1.0))
        }
    }
}
// Worn or loose rounds that go up count too.
on_sta_round_detonated(fn(point, fast) { rocket_exploded(point) })
let armory = subway_spawn_armory({
    socket = socket rank = grab_rank on_rocket_explosion = rocket_exploded
    can_fire = combat_health.can_fire
    // A pistol hit may be on the other player or on a raider.
    on_pistol_hit = fn(hit) {
        combat_health.pistol_hit(hit)
        raider_hits.pistol_hit(hit)
    }
    // A plasma bolt may be on the other player or on a raider.
    on_plasma_hit = fn(hit) {
        combat_health.plasma_hit(hit)
        raider_hits.plasma_hit(hit)
    }
    at = [-18.3, layout.platform.top, layout.platform.min_z + 0.6] yaw = 0.0
    // A rocket launcher on each station floor: the lower platform's east end,
    // and the upper hall's north wall with a rocket cabinet beside it.
    launchers = [
        { at = [14.0, layout.platform.top, layout.platform.min_z + 0.6] yaw = 0.0 },
        { at = [4.0, layout.upper.platform_top, layout.upper.hall.min_z + 1.2] yaw = 0.0 cabinet = true },
    ]
})
armory.root
fn bind_local_item(item) {
    if use_desktop { item.bind_pointer(query("[name='local_desktop_pointer']")) }
    if use_xr {
        item.bind_pointer(query("[name='local_left_pointer']"))
        item.bind_pointer(query("[name='local_right_pointer']"))
    }
}
for item in armory.shared { bind_local_item(item) }
let xr_gamepad = query("#local_xr_locomotion")
if xr_gamepad { require_leg_rockets_for_flight(local.root, xr_gamepad, local.health) }
// The Mittens' truck's plasma cannon takes the weapon input too; nobody
// holding it, it ignores it.
let truck_turrets = { list = [] }
ship_input_controller(false, armory.grips, armory.pistols, fn(kind, event) {
    for turret in truck_turrets.list { turret.ship_input(kind, event) }
})

// NPC Mitten raiders, as many as the security room's paw buttons ask for
// (the host spawns them at the line's end towns).
// Raiders fight the nearest hostile: either player, or an armed security
// turret (the security wing is built below; threat_sources finds it).
fn raider_hostiles() {
    let out = []
    if combat_health.alive() {
        out.push({ point = local.head.world_trs().translation kind = "local" alive = combat_health.alive })
    }
    if remote_center.player && combat_health.remote_alive() {
        out.push({ point = remote_center.player.head.world_trs().translation kind = "remote" alive = combat_health.remote_alive })
    }
    if threat_sources.security {
        let cameras = threat_sources.security.cameras
        for c in range(len(cameras)) {
            let camera = cameras[c]
            if camera.armed() { out.push({ point = camera.root.world_trs().translation kind = "turret" index = c }) }
        }
    }
    return out
}
// Raiders draw only in your room or one room away (the room graph's loaded
// rooms); outside any room (on the train outside, on the terrace) while
// the outside is drawn and within RAIDER_SEEN metres. The graph is made later: raider_view holds the test until then.
let RAIDER_SEEN = 30.0
let raider_view = { visible_at = null }
// The Mittens' truck: a pickup with a plasma cannon on the back of its bed,
// facing out over the tailgate (as Minimal Town's), parked on the main
// road's north shoulder facing west toward the crossing. Raiders respawn
// beside it and drive it at the station (subway_raider_transport.mms).
fn mitten_truck_cargo(vehicle_id) {
    let turret = mountable_turret("subway_mitten_truck_turret", {
        socket = socket channel = vehicle_id + ".turret" separate_footing = true gun = "plasma"
        left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
        can_fire = combat_health.can_fire
        on_hit = fn(hit) { raider_hits.plasma_hit(hit) }
    })
    // One truck carries a cannon: this life's replaces the wreck's.
    truck_turrets.list = [turret]
    let turret_root = turret.root
    let turret_footing = turret.footing
    // Bind with let: a component written inline in a table stays unbuilt.
    let cargo = T {
        name = "subway_mitten_truck_cargo"
        T.position(0.0, -0.04, 0.52).rotation(0.0, Math.pi, 0.0) { turret_root }
    }
    let footing = T.position(0.0, -0.04, 0.52).rotation(0.0, Math.pi, 0.0) { turret_footing }
    return { root = cargo footing = footing connect = turret.connect disconnect = turret.disconnect }
}
let MITTEN_TRUCK = 2
let pickups = sakura_pickup_fleet(socket, grab_rank, null, layout.terrace.y, true, [175.0, 56.0], {
    slots = [
        { x = 175.0 y = layout.terrace.y z = 56.0 yaw = -1.4 color = [1.0, 0.86, 0.34] },
        { x = 250.0 y = layout.terrace.y z = 58.0 yaw = 1.7 color = [0.62, 0.78, 0.92] },
        { x = 150.0 y = layout.terrace.y z = 56.5 yaw = Math.pi / 2.0 color = [0.55, 0.2, 0.24] bed_cargo = mitten_truck_cargo },
    ]
})
pickups.root
let raiders = subway_mitten_raiders({ layout = layout control = control player = local host = net.is_host() train = train
    hostiles = raider_hostiles pickups = pickups mitten_truck = MITTEN_TRUCK respawn_seconds = 30.0
    remote_head = fn() {
        if !remote_center.player { return null }
        return remote_center.player.head.world_trs().translation
    }
    visible_at = fn(point) {
        if !raider_view.visible_at { return true }
        return raider_view.visible_at(point)
    }
    // Ten landing shots are a rocket's worth of damage to a camera.
    on_turret_hit = fn(c, points) { control.damage_camera(c, points / 10.0) }
    on_player_hit = combat_health.local_hit player_alive = combat_health.alive
    // Shown to the other player, who is shot by them too.
    socket = socket on_remote_hit = combat_health.remote_hit })
raiders.root
raider_hits.pistol_hit = raiders.pistol_hit
raider_hits.rocket_splash = raiders.rocket_splash
raider_hits.plasma_hit = raiders.plasma_hit

// The train hitting a pickup: a blast at the truck (a cut into its parts
// and a shove, as a rocket's), stronger the faster the train; at speed it
// wrecks the truck, which respawns in its parking slot a few seconds
// later. The machine running the train decides; the blast replays on the
// other player's machine over its own channel, and the respawn goes through
// the fleet's.
let TRAIN_WRECK_SPEED = 4.0
let TRAIN_WRECK_SECONDS = 4.0
let train_impacts = shared_impact({ socket = socket name = "subway.train" apply = fn(point, amount, rotation) {
    Damage.at(point[0], point[1], point[2], 2.5, amount).blast(10.0, 14.0, 6.0)
    rocket_explosion(point, rotation)
} })
let train_hits = { now = 0.0 last = {} wrecks = [] }
train.on_strike(fn(event, car) {
    let index = pickups.truck_index(event.movement_target)
    if index < 0 { return }
    let key = "" + index
    if train_hits.last[key] != null && train_hits.now - train_hits.last[key] < 1.5 { return }
    train_hits.last[key] = train_hits.now
    let speed = train.speed()
    let p = event.movement_target.world_trs().translation
    train_impacts.hit([p[0], p[1] + 0.8, p[2]], 4.0 + speed * 1.2, null)
    if speed >= TRAIN_WRECK_SPEED { train_hits.wrecks.push({ index = index at = train_hits.now + TRAIN_WRECK_SECONDS }) }
})
fn tick_train_hits(dt) {
    train_hits.now = train_hits.now + dt
    if len(train_hits.wrecks) == 0 { return }
    let waiting = []
    for wreck in train_hits.wrecks {
        if wreck.at <= train_hits.now { pickups.respawn_one(wreck.index) } else { waiting.push(wreck) }
    }
    train_hits.wrecks = waiting
}

// The other player, and what travels with them.
// Built further down (the security wing's stall doors), joined to the
// connection here.
let late_links = { list = [] }
// Each player wears a built-in shield; shots drain it before your health.
// Shield power-ups (as Minimal Town's): two blue beside the spawn armory and
// a yellow one by the upper station's launcher; click one to use it. The
// other player sees the effect and their copy of your shield follows.
// Their player's shield mount carries remote_anchor (and this machine's copy
// of their shield) while they're here.
let shield_mounts = shared_mounts()
let remote_anchor = T { name = "subway_remote_shield_anchor" }
let remote_parking = T { name = "subway_remote_shield_parking" remote_anchor }
remote_parking
let shields = arena_shields(socket, grab_rank, shield_mounts, local, { root = remote_anchor shield_mount = remote_anchor },
    [[-14.9, layout.platform.top + 0.24, layout.platform.min_z + 0.8],
        [-13.7, layout.platform.top + 0.24, layout.platform.min_z + 0.8],
        [5.6, layout.upper.platform_top + 0.24, layout.upper.hall.min_z + 1.2]],
    combat_health.can_fire)
shields.root
combat_health.bind_shields(shields)
bind_local_item(shields)
late_links.list.push(shields)
late_links.list.push(raiders)
let players = peer_players({
    net = net socket = socket remote_port = remote_port local = local use_xr = use_xr use_desktop = use_desktop
    remote_spawn = peer_spawn on_status = fn(text) { print("[subway-station] " + text) }
    remote_shield_mount = true
    on_remote = fn(remote) {
        remote_center.player = remote
        combat_health.bind(local.health, remote.health, remote.hit_zone)
        remote.shield_mount.attach(remote_anchor)
        remote_anchor.trs({ translation = [0.0, 0.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
    }
    on_remote_removed = fn() {
        // Keep the anchor: worn shields hold it.
        remote_parking.attach(remote_anchor)
        remote_center.player = null
        combat_health.bind(local.health, no_health_bar, null)
    }
    on_connect = fn(group, address) {
        combat_health.connect(group, address)
        train.connect(group, address)
        pickups.connect(group, address)
        train_impacts.connect(group, address)
        control.connect(group, address)
        armory.connect(group, address)
        for link in late_links.list { link.connect(group, address) }
    }
    on_disconnect = fn() {
        combat_health.disconnect()
        train.disconnect()
        pickups.disconnect()
        train_impacts.disconnect()
        control.disconnect()
        armory.disconnect()
        for link in late_links.list { link.disconnect() }
    }
})
players.root
on_global("FrameTick", fn(event) {
    players.tick(event.dt_sec)
    train.tick(event.dt_sec)
    pickups.tick(event.dt_sec)
    control.tick(event.dt_sec)
    tick_train_hits(event.dt_sec)
})

// The Panels dock by the spawn: avatar, mirror, input, humanoid (height and
// floor), graphics and network.
let panels = player_dock({
    prefix = "subway" at = spawn yaw = 0.0 local = local use_xr = use_xr use_desktop = use_desktop
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root

// What's under the mountain past its entrances (the rest of the tunnel and
// track, both stations, the security wing) and what's outside past them (the
// long runs of track, trees, pool buildings) are built once and then drawn or
// not (set_rendered) as you go in and out, by zone events on your movement
// root; they keep their state (doors, damage, a built washroom) and
// collision while not drawn:
//   deep: well inside the mountain, past both entrances;
//   east, west: round each portal, from inside its curve out onto the
//     terrace;
// Inside, a room graph (room_graph.mms) draws only your room and the rooms
// next to it (see below).
// Inside draws while you're deep or at either entrance; outside draws while
// you're not deep. The entrances themselves (the tunnel and track from
// halfway round each curve to the end of the turn outside) always draw.
// The portal bake draws both (LOAD_EVERYTHING).
let LOAD_EVERYTHING = false
let stations = subway_loop_stations(layout, terrain.dark)
// The launchers draw with their floors, and the armory (its rack, stand,
// cabinets and the weapons on them) with the lower station it stands in.
// A weapon you hold goes with your hand; one dropped elsewhere goes back
// under the armory, so it draws with the lower station.
stations.lower.attach(armory.launcher_stands[0])
stations.upper.attach(armory.launcher_stands[1])
stations.lower.attach(armory.root)
// While the headset looks through a camera, its station and the rooms next
// to it load as if you were there (graph.view_from); a capture from a
// camera keeps its station drawn for 5 s (the room graph, below).
// By feed: the four cameras, then the drone (parked in the lower station).
let CAMERA_ROOMS = ["lower", "lower", "upper", null, "lower"]
let CAPTURE_HOLD = 5.0
let rooms_ref = { graph = null }
fn scope_view(index) {
    let graph = rooms_ref.graph
    if !graph { return }
    let id = null
    if index >= 0 && index < len(CAMERA_ROOMS) { id = CAMERA_ROOMS[index] }
    graph.view_from(id)
}
// Armed turrets guard their cameras' rooms (CAMERA_ROOMS): anyone in one
// draws its aim, and each shot that lands on you costs TURRET_SHOT health.
let TURRET_SHOT = 0.4
// A crawl-through vent from the security room (under its desk, behind a
// grate you move out of the way) to the boiler room: its own room.
let vent = subway_security_vent(layout)
vent.root
// Its grates move for both players: whoever grabs one streams its pose.
let vent_grates = []
for i in range(len(vent.grates)) {
    let grate = shared_grabbable({ socket = socket rank = grab_rank name = "subway.vent.grate." + i target = vent.grates[i] })
    grate.root
    bind_local_item(grate)
    late_links.list.push(grate)
    vent_grates.push(grate)
}
let security = subway_loop_security(layout, terrain.dark, local, { control = control socket = socket on_scope_view = scope_view
    room_vent = vent.room_opening
    extra_targets = raiders.targets player_alive = combat_health.alive camera_rooms = CAMERA_ROOMS
    // The turrets' hits reach the raiders (pistol rays and plasma bolts).
    on_turret_hit_ray = fn(hit) {
        if hit["other_zone"] { raider_hits.plasma_hit(hit) } else { raider_hits.pistol_hit(hit) }
    }
    locate = fn(point) {
        if !rooms_ref.graph { return null }
        return rooms_ref.graph.locate(point)
    }
    on_rocket_explosion = fn(point) {
        rocket_exploded(point)
        if control.state.attack_players { combat_health.rocket_splash(point) }
    }
    on_local_shot = fn() { combat_health.local_hit(TURRET_SHOT) }
    // A camera that sees someone captures every 2 s, but only while the
    // security room is drawn (no one else sees the monitors); its station
    // stays drawn a moment for the capture.
    on_camera_sighting = fn(index) {
        let graph = rooms_ref.graph
        if !graph || !graph.loaded("security_room") { return false }
        if index < len(CAMERA_ROOMS) && CAMERA_ROOMS[index] != null { graph.hold(CAMERA_ROOMS[index], CAPTURE_HOLD) }
        return true
    } })
threat_sources.security = security
late_links.list.push(security)
// Each station camera draws with its station (the room graph hides it with
// the room); it keeps watching either way. Positions are world, as are the
// station views'.
let CAMERA_VIEWS = { lower = stations.lower upper = stations.upper }
for i in range(len(CAMERA_ROOMS)) {
    let id = CAMERA_ROOMS[i]
    if id != null && CAMERA_VIEWS[id] && i < len(security.camera_spots) { CAMERA_VIEWS[id].attach(security.camera_spots[i]) }
}

// An attack drone (small_truck) parked on the lower platform facing the
// tracks, halfway between two of its pillars (they stand every 6 m from
// x = -18, in line with it): armed, it guards the lower station against raiders (never
// players), and any security monitor can show it: plug the headset into
// that monitor and put it on to drive and shoot. docs/task/subway-attack-drones.md.
let drone = small_truck({
    name = "subway_drone_0" position = [-3.0, layout.platform.top, -36.5] yaw = Math.pi
    targets = raiders.targets
    in_area = fn(entry) {
        if !rooms_ref.graph { return false }
        return rooms_ref.graph.locate(entry.point) == "lower"
    }
    on_hit = fn(hit) { raider_hits.pistol_hit(hit) }
})
drone.root
drone.set_armed(true)
headset_ref.headset = security.room.headset
// A feed on every monitor: plug the headset into one showing it to drive.
security.room.add_unit({ label = "Drone 1" camera = drone.turret drive = drone.set_control_input })
// The pool hall's roof above the mountain's top, seen from outside.
let pool_cap = security.pool_cap
let inner = terrain.build_interior()
let stations_root = stations.root
let security_root = security.root
let boiler = subway_loop_boiler_room(layout, { west_vent = vent.boiler_opening })
let boiler_root = boiler.root
let interior = T { name = "subway_interior" inner stations_root security_root boiler_root }
interior
let exterior = terrain.build_exterior(local.root)
exterior
exterior.attach(pool_cap)
// Roads on the terrace and the level crossing (its gates close while the
// train is near), with the rest of the outside.
let roads = subway_loop_roads(layout, train.position)
exterior.attach(roads.root)
// The upper line out the back: its portal, the trestle over the cove, the
// coast and the sea, and the town's headland (outside, like the rest).
let back_line = subway_back_line(layout, terrain.dark, {
    sun_direction = SUN sun_color = SUN_COLOR horizon_color = SKY_HORIZON zenith_color = SKY_ZENITH
})
exterior.attach(back_line.root)
// The terrain's shell (plain, terrace, cliffs, plateaus, hill), the sky,
// clouds and the mountain's grassy top, the pool hall's roof and the parked
// pickups go with the outside while parked. Until you leave the deep
// zone (near a portal or past one), the portals' splats show
// the daylight.
let loaded = { deep = true east = false west = false back = false interior = null exterior = null sky = null }
fn apply_loading() {
    let want_interior = LOAD_EVERYTHING || loaded.deep || loaded.east || loaded.west || loaded.back
    let want_exterior = LOAD_EVERYTHING || !loaded.deep || loaded.back
    let want_sky = want_exterior
    if want_sky != loaded.sky {
        loaded.sky = want_sky
        sky_view.set_rendered(want_sky)
        terrain.top.set_rendered(want_sky)
    }
    if want_interior != loaded.interior {
        loaded.interior = want_interior
        interior.set_rendered(want_interior)
    }
    if want_exterior != loaded.exterior {
        loaded.exterior = want_exterior
        exterior.set_rendered(want_exterior)
        terrain.shell.set_rendered(want_exterior)
        // The sea's waves move only while the outside is drawn.
        if back_line { back_line.sea.set_active(want_exterior) }
    }
}
let portal_mid_x = layout.straight_half + layout.curve_radius
let deep_zone = Zone.cube([88.0, 12.0, 33.0]).enable_events() { name = "subway_deep_zone" }
let east_zone = Zone.cube([25.0, 15.0, 32.0]).enable_events() { name = "subway_east_entrance_zone" }
let west_zone = Zone.cube([25.0, 15.0, 32.0]).enable_events() { name = "subway_west_entrance_zone" }
T.position(0.0, 2.0, -55.0) { deep_zone }
T.position(portal_mid_x, 5.0, 8.0) { east_zone }
T.position(-portal_mid_x, 5.0, 8.0) { west_zone }
// The upper line's way out the back: the last BACK_APPROACH metres of its
// tunnel, its portal and a little past the mouth. Both inside and outside
// draw here, so the outside (and what the back glow's splats blend over)
// is there before you reach the opening.
let BACK_APPROACH = 5.0
let back_zone_min_z = layout.back_line.mouth_z - 4.0
let back_zone_max_z = layout.upper.min_z + BACK_APPROACH
// Zone.cube takes half extents: the track's width in the tunnel, floor to
// ceiling, and the stretch from 5 m inside the end out past the mouth.
let back_zone = Zone.cube([(layout.upper.tunnel_max_x - layout.upper.tunnel_min_x) / 2.0, (layout.upper.ceiling - layout.upper.floor + 1.0) / 2.0,
    (back_zone_max_z - back_zone_min_z) / 2.0]).enable_events() { name = "subway_back_exit_zone" }
T.position((layout.upper.tunnel_min_x + layout.upper.tunnel_max_x) / 2.0, (layout.upper.floor - 0.5 + layout.upper.ceiling + 0.5) / 2.0,
    (back_zone_min_z + back_zone_max_z) / 2.0) { back_zone }
fn watch_zone(zone, field) {
    on(zone, "ZoneEntered", fn(event) {
        if event.movement_target != local.root { return }
        loaded[field] = true
        apply_loading()
    })
    on(zone, "ZoneExited", fn(event) {
        if event.movement_target != local.root { return }
        loaded[field] = false
        apply_loading()
    })
}
watch_zone(deep_zone, "deep")
watch_zone(east_zone, "east")
watch_zone(west_zone, "west")
watch_zone(back_zone, "back")
// You start on the lower platform, deep inside.
apply_loading()

// Inside: rooms, linked as they connect, each drawn only while it's your
// room or one link from it (your room: the one whose zone you entered last
// and are still in; between zones you stay where you were). The stairwell
// is a room of its own between the stations; blast doors and vent grates
// draw while either room they stand between is (draw_with); collision
// stays everywhere. The cameras round the stations always draw.
// graph.rooms() and graph.links() are
// the map's topology (the security room's room map, below), and
// graph.distance(id) a level-of-detail signal.
let graph = room_graph({ player = local.root load_distance = 1 })
rooms_ref.graph = graph
let upper = layout.upper
let room_zones = T { name = "subway_room_zones" }
room_zones
fn room_zone(name, x0, x1, y0, y1, z0, z1) {
    let one = room_box(name, x0, x1, y0, y1, z0, z1)
    room_zones.attach(one.spot)
    return one.zone
}
let hall = layout.hall
let stairwell = layout.stairwell
// The lower station includes the tunnel by it: past the hall's ends round
// the two inner curves (inner: their walls, track and lamps), as the upper
// station includes its own tunnel. Each curve's box: from the hall's end
// round a quarter ring of radius curve_radius about (+-straight_half, 0),
// the tunnel half_width either side. Each portal's entrance is then one
// room away from the station, and the far portal two from the near one.
let ring_reach = layout.straight_half + layout.curve_radius * 0.75 + layout.tunnel.half_width
let ring_near_z = layout.straight_z - layout.tunnel.half_width - 1.0
let ring_far_z = -layout.curve_radius * 0.7071 + layout.tunnel.half_width + 1.0
graph.room({ id = "lower" views = [stations.lower, inner] zones = [
    room_zone("subway_lower_room_zone", hall.min_x, hall.max_x, -1.0, layout.tunnel.height, hall.min_z, hall.max_z),
    room_zone("subway_lower_west_tunnel_zone", -ring_reach, hall.min_x, -1.0, layout.tunnel.height, ring_near_z, ring_far_z),
    room_zone("subway_lower_east_tunnel_zone", hall.max_x, ring_reach, -1.0, layout.tunnel.height, ring_near_z, ring_far_z),
] })
graph.room({ id = "stairwell" views = [stations.stairwell] zones = [
    room_zone("subway_stairwell_room_zone", stairwell.min_x, stairwell.max_x, -1.0, upper.platform_top + 0.5,
        stairwell.min_z, stairwell.max_z),
] })
graph.room({ id = "upper" views = [stations.upper] zones = [
    room_zone("subway_upper_room_zone", upper.hall.min_x, upper.hall.max_x, upper.platform_top - 1.5, upper.ceiling,
        upper.hall.min_z, upper.hall.max_z),
    room_zone("subway_upper_tunnel_room_zone", upper.tunnel_min_x, upper.tunnel_max_x, upper.floor - 0.5, upper.ceiling,
        upper.min_z, upper.max_z),
] })
// Each portal's entrance (the tunnel's outer half curve, its track and
// lamp) is a room off the lower station. Its zone is the portal's box (from
// inside the curve out onto the terrace), so coming in from outside loads
// it and the tunnel beyond it.
for side in [["west", -1.0], ["east", 1.0]] {
    let x = side[1] * portal_mid_x
    graph.room({ id = side[0] + "_entrance" views = [terrain.entrances[side[0]]] zones = [
        room_zone("subway_" + side[0] + "_entrance_room_zone", x - 25.0, x + 25.0, -10.0, 20.0, 8.0 - 32.0, 8.0 + 32.0),
    ] })
}
for spec in security.rooms { graph.room(spec) }
for spec in boiler.rooms { graph.room(spec) }
graph.room(vent.room)
for pair in [["lower", "west_entrance"], ["lower", "east_entrance"], ["lower", "stairwell"], ["stairwell", "upper"], ["upper", "corridor"], ["upper", "tiled_hall"],
    ["corridor", "boiler_hall"], ["security_room", "vent"], ["vent", "boiler"]] { graph.link(pair[0], pair[1]) }
for pair in security.links { graph.link(pair[0], pair[1]) }
for pair in boiler.links { graph.link(pair[0], pair[1]) }
graph.on_change(fn(id) { print("[subway-station] room: " + id) })
// What stands between two rooms draws while either is loaded: the blast
// doors, and the vent's grates (the security end in the security room's
// back wall, the boiler end in the boiler room's west wall).
for part in security.door_parts { graph.draw_with(part.node, part.rooms) }
if len(vent_grates) > 0 { graph.draw_with(vent_grates[0].root, ["security_room", "vent"]) }
if len(vent_grates) > 1 { graph.draw_with(vent_grates[1].root, ["boiler", "vent"]) }
raider_view.visible_at = fn(point) {
    let id = graph.locate(point)
    if id != null { return graph.loaded(id) }
    if loaded.exterior != true { return false }
    let head = local.head.world_trs().translation
    let d = [point[0] - head[0], point[1] - head[1], point[2] - head[2]]
    return d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < RAIDER_SEEN * RAIDER_SEEN
}
// Things that move (the train's cars with whoever rides them, the drone)
// draw where they can be seen: in a loaded room, or outside every room
// while the outside is drawn. Checked four times a second.
fn seen_at(point) {
    let id = graph.locate(point)
    if id != null { return graph.loaded(id) }
    return loaded.exterior == true
}
let movers = []
for car in train.cars() { movers.push({ node = car.root drawn = null }) }
// The drone's body (its root is the Velocity, not a transform).
movers.push({ node = drone.body drawn = null })
let movers_clock = { wait = 0.0 }
on_global("FrameTick", fn(event) {
    movers_clock.wait = movers_clock.wait - event.dt_sec
    if movers_clock.wait > 0.0 { return }
    movers_clock.wait = 0.25
    Profile.begin("subway.movers")
    pickups.update_visibility(seen_at)
    for mover in movers {
        let drawn = seen_at(mover.node.world_trs().translation)
        if drawn != mover.drawn {
            mover.drawn = drawn
            mover.node.set_rendered(drawn)
        }
    }
    Profile.end("subway.movers")
})
// A capture from a camera keeps its station drawn a little while.
control.listen(fn(kind, index) {
    if kind != "capture" || index >= len(CAMERA_ROOMS) { return }
    let id = CAMERA_ROOMS[index]
    if id != null { graph.hold(id, CAPTURE_HOLD) }
})
if !LOAD_EVERYTHING { graph.start("lower") }

// The security room's map of the room graph, on its right-hand wall: the
// rooms and links, and who is in which room (you, the other player, the
// raiders), updated only while the security room is loaded.
let ROOM_LABELS = {
    lower = "Lower" stairwell = "Stairs" upper = "Upper" corridor = "Corridor" security_room = "Security" vent = "Vent"
    tiled_hall = "Tiled hall" washroom = "Washroom" pool = "Pool" boiler_hall = "Boiler hall" boiler = "Boiler"
    west_entrance = "West portal" east_entrance = "East portal"
}
// The station's map. On the left, a floor plan of the mountain's rooms to
// scale, from the room graph's zones (north up, higher floors drawn over
// lower): each room lit while loaded and dark while not, with the count;
// the blast doors' buttons where the doors are; markers show who is in
// which room. On the right, the whole line as a schematic, metro style
// (not to scale): the lower line west to east through the mountain, the
// upper line out of its back to the coast town.
let MOUNTAIN_COLOR = [0.86, 0.80, 0.72]
let LOWER_LINE = [0.85, 0.62, 0.10]
let UPPER_LINE = [0.20, 0.50, 0.80]
let STATION_MAP = {
    labels = ROOM_LABELS
    // The lower station golden, the upper (line 2, above and behind it) beige, the
    // security corridor purple, the security room a dusty blue, the boiler
    // rooms pale maroon, the washroom pink, the pool cyan.
    colors = {
        lower = [0.95, 0.80, 0.42] upper = [0.93, 0.86, 0.74] corridor = [0.78, 0.66, 0.92]
        security_room = [0.52, 0.62, 0.76] boiler_hall = [0.86, 0.62, 0.64] boiler = [0.80, 0.55, 0.58]
        washroom = [0.98, 0.76, 0.86] pool = [0.62, 0.92, 0.94] vent = [0.74, 0.76, 0.78]
        west_entrance = [0.55, 0.55, 0.58] east_entrance = [0.55, 0.55, 0.58]
    }
    plan = { rect = [0.01, 0.19, 0.47, 0.99] margin = 2.0 }
    plan_lines = [
        { points = [[hall.min_x - 40.0, layout.straight_z], [hall.max_x + 40.0, layout.straight_z]] color = LOWER_LINE },
    ]
    areas = [{ rect = [0.58, 0.16, 0.78, 0.94] color = MOUNTAIN_COLOR label = "Mountain" }]
    lines = [
        { points = [[0.50, 0.82], [0.99, 0.82]] color = LOWER_LINE stops = [
            { at = [0.52, 0.82] label = "West end" }, { at = [0.58, 0.82] label = "West portal" },
            { at = [0.68, 0.82] label = "Lower station" }, { at = [0.78, 0.82] label = "East portal" },
            { at = [0.87, 0.82] label = "Pools" }, { at = [0.97, 0.82] label = "East end" },
        ] },
        { points = [[0.68, 0.50], [0.68, 0.26], [0.97, 0.26]] color = UPPER_LINE stops = [
            { at = [0.68, 0.50] label = "Upper station" }, { at = [0.78, 0.26] label = "Back portal" },
            { at = [0.95, 0.26] label = "Coast town" },
        ] },
    ]
}
fn station_map(extra) {
    let options = {}
    for key in ["labels", "colors", "plan", "plan_lines", "areas", "lines"] { options[key] = STATION_MAP[key] }
    for key in ["name", "width", "height", "title", "tracked", "doors", "grabbable", "highlight_current"] {
        if extra[key] != null { options[key] = extra[key] }
    }
    return room_graph_map(graph, options)
}
let room_map = station_map({
    name = "subway_station_map" width = 6.4 height = 1.8 title = "Subway Station"
    doors = security.map_doors
    tracked = fn() {
        let out = [{ point = local.head.world_trs().translation kind = "player" }]
        if remote_center.player { out.push({ point = remote_center.player.head.world_trs().translation kind = "remote" }) }
        for point in raiders.positions() { out.push({ point = point kind = "npc" }) }
        return out
    }
})
security.map_slot.attach(room_map)
security.attach_door_map(room_map)
fn follow_security_room(id) { room_map.set_active(graph.loaded("security_room")) }
graph.on_change(follow_security_room)
follow_security_room(graph.current())

// From outside, a dark film just inside each portal keeps the tunnel looking
// dark: one transparent black sheet per portal, easing out over the last
// FILM_FADE metres as you walk up to it, and taken out of the scene while you're in
// the tunnel (built again when you come back out).
let FILM_ALPHA = 0.8
let FILM_FADE = 20.0
let film_holder = T { name = "subway_portal_film_holder" Raycastable.disabled() }
film_holder
let films = { root = null sheets = [] alpha = -1.0 }
fn build_films() {
    let root = T {
        name = "subway_portal_films"
        for side in [-1.0, 1.0] {
            T.position(side * portal_x, tunnel.height / 2.0, -1.3).scale(2.0 * tunnel.half_width, tunnel.height, 0.02) {
                R.cube() { C.rgba(0.0, 0.0, 0.0, FILM_ALPHA) }
            }
        }
    }
    film_holder.attach(root)
    films.root = root
    films.sheets = root.query_all("renderable")
    films.alpha = -1.0
}
build_films()

// Ten times a second, from where you are:
//   the portal glow: full from 7 m inside the cliff, none outside it (or
//   above the lower tunnel), the splats hidden while it's none;
//   the films: gone while you're inside, otherwise easing out within
//   FILM_FADE metres of the nearer portal.
let portal_fade = { elapsed = 0.0 level = -1.0 back_level = -1.0 }
let back_film = { alpha = -1.0 }
on_global("FrameTick", fn(event) {
    portal_fade.elapsed = portal_fade.elapsed + event.dt_sec
    if portal_fade.elapsed < 0.1 { return }
    portal_fade.elapsed = 0.0
    let p = local.root.world_trs().translation

    // Under the mountain (not out on the coast behind it).
    let behind = p[2] < layout.mountain.min_z + 2.0
    let inside = p[2] < -0.5 && !behind && p[1] < layout.mountain.top
    if inside && films.root {
        films.root.remove_subtree()
        films.root = null
    }
    if !inside {
        if !films.root { build_films() }
        let nearest = 1000.0
        for side in [-1.0, 1.0] {
            let dx = p[0] - side * portal_x
            let d = Math.sqrt(dx * dx + p[2] * p[2])
            if d < nearest { nearest = d }
        }
        // Easing in from 2 m to FILM_FADE metres away.
        let t = Math.clamp((nearest - 2.0) / (FILM_FADE - 2.0), 0.0, 1.0)
        let alpha = FILM_ALPHA * t * t * (3.0 - 2.0 * t)
        alpha = Math.floor(alpha * 20.0 + 0.5) / 20.0
        if alpha != films.alpha {
            films.alpha = alpha
            for sheet in films.sheets { sheet.set_color([0.0, 0.0, 0.0, alpha]) }
        }
    }

    // The back portal's film, easing out as you come up to it (as the
    // front ones do).
    let bp = back_line.portal
    let back_d = Math.sqrt((p[0] - bp[0]) * (p[0] - bp[0]) + (p[2] - bp[2]) * (p[2] - bp[2]))
    let bt = Math.clamp((back_d - 2.0) / (FILM_FADE - 2.0), 0.0, 1.0)
    let back_alpha = Math.floor(FILM_ALPHA * bt * bt * (3.0 - 2.0 * bt) * 20.0 + 0.5) / 20.0
    if !PORTAL_FILMS { back_alpha = 0.0 }
    // The film darkens the tunnel for someone outside looking in. From the
    // station side of it (the outside loads 5 m before the tunnel's end) it
    // would darken the view out instead.
    if p[2] > upper.min_z - 1.0 { back_alpha = 0.0 }
    if back_alpha != back_film.alpha {
        back_film.alpha = back_alpha
        back_line.film.set_color([0.0, 0.0, 0.0, back_alpha])
    }

    // The back glow: full from 7 m inside the upper tunnel's end, none past
    // it or off the upper line.
    let back_level = Math.clamp((p[2] - upper.min_z - 1.0) / 6.0, 0.0, 1.0)
    if p[1] < upper.floor - 1.0 || p[0] < upper.hall.min_x - 1.0 || p[0] > upper.tunnel_max_x + 1.0 { back_level = 0.0 }
    back_level = Math.floor(back_level * 20.0 + 0.5) / 20.0
    if back_level != portal_fade.back_level {
        let was_shown = portal_fade.back_level > 0.0
        if (back_level > 0.0) != was_shown || portal_fade.back_level < 0.0 {
            let s = 0.0
            if back_level > 0.0 { s = 1.0 }
            back_splats.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [s, s, s])
        }
        portal_fade.back_level = back_level
        back_glow.set_input("intensity", PORTAL_GLOW * back_level)
    }

    let level = Math.clamp((-p[2] - 1.0) / 6.0, 0.0, 1.0)
    if p[1] > tunnel.height || behind { level = 0.0 }
    level = Math.floor(level * 20.0 + 0.5) / 20.0
    if level == portal_fade.level { return }
    let shown = level > 0.0
    if shown != (portal_fade.level > 0.0) || portal_fade.level < 0.0 {
        let s = 0.0
        if shown { s = 1.0 }
        portal_splats.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [s, s, s])
    }
    portal_fade.level = level
    portal_glow.set_input("intensity", PORTAL_GLOW * level)
})

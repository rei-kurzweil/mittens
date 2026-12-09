// Radio Tower. A two-peer variant of Splats of Dreams.
// MITTENS_MULTIPLAYER_ROLE=host|client; the client sets
// MITTENS_MULTIPLAYER_ADDR to the host's address. The gameplay channel
// uses UDP 7031 on the host and 7032 on the client.
//
// View flags: XR by default; MITTENS_VIEW=desktop (or flat) for a desktop
// window (WASD, Shift runs, mouse look; Escape frees the pointer, a click
// takes it again; V toggles the camera view), MITTENS_VIEW=xr (or vr) for XR:
//
//   MITTENS_VIEW=desktop cargo run --release -- load examples/radio-tower.mms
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
print("[radio-tower] MITTENS_VIEW='" + requested_view + "', running " + chosen_view)

import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { gaussian_clouds } from "../assets/components/backgrounds/gaussian_clouds.mms"
import { lilac_night_sky } from "../assets/components/backgrounds/lilac_night_sky.mms"
import { kawaii_stars_glow } from "../assets/components/backgrounds/kawaii_stars_glow.mms"
import { fountain_pond, fountain_night_look } from "../assets/components/dreams_of_fountains_world.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"

import { peer_players } from "../assets/components/network/peer_players.mms"
import { shared_player_health } from "../assets/components/network/shared_player_health.mms"
import { shared_ammo_stock } from "../assets/components/network/shared_ammo_stock.mms"
import { radio_tower_layout } from "../assets/components/radio_tower_platforms.mms"
import { radio_tower_skyline } from "../assets/components/radio_tower_skyline.mms"
import { radio_tower_armory } from "../assets/components/radio_tower_armory.mms"
import { radio_tower_station } from "../assets/components/radio_tower_station.mms"
import { ship_input_controller } from "../assets/components/ship_input_controller.mms"
import { player_down_hooks } from "../assets/components/characters/downed.mms"
import { after_seconds } from "../assets/components/characters/target_combat.mms"
import { require_leg_rockets_for_flight } from "../assets/components/characters/rocket_flight_equipment.mms"

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
if use_xr { XR.on() } else { XR.off() }
Clock.bpm(120.0)
let moon = [-0.70, 0.38, 0.60]
BGC.rgba(0.02, 0.025, 0.07, 1.0)
lilac_night_sky({ moon_direction = moon })
kawaii_stars_glow({}).root
AL.rgb(0.12, 0.12, 0.24)
T.position(moon[0] * 10.0, moon[1] * 10.0, moon[2] * 10.0) { DL.color(0.55, 0.68, 1.0).intensity(0.75) }
T.position(5.0, 7.0, -6.0) { DL.color(0.70, 0.58, 1.0).intensity(0.35) }

// Distant moonlit banks. The skyline places its own banks within beacon range.
gaussian_clouds([
    [-40.0,  9.0,  -7.0, 19.0],
    [-46.0, 13.0,  16.0, 22.0],
    [-30.0, 10.5, -28.0, 16.0],
    [ 19.0,  9.5, -45.0, 23.0],
    [ 51.0, 15.5, -22.0, 28.0],
    [ 50.0, 20.0,  45.0, 22.0],
], {
    light_direction = moon light_color = [0.28, 0.35, 0.57] ambient_color = [0.15, 0.18, 0.30]
    ambient = 0.70 opacity = 0.43 splats_per_bank = 44.0 falloff = 4.3 directional_gain = 0.13
})
radio_tower_skyline(moon)

let net = MultiplayerSession.from_env() {}
net
let host = net.is_host()
let rank = 1
let port = 7031
let remote_port = 7032
if !host { rank = 2 port = 7032 remote_port = 7031 }
let socket = UdpSocket.bind("0.0.0.0:" + port) {}
socket
on_global("UdpState", fn(event) {
    if event.message != "" { print("[radio-tower] channel: " + event.message) }
})

let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 120.0 show_health = true voice_level = voice_level
    mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
})
local.label.set_text(net.local_name())
let spawn = [4.5, 0.0, 0.72]
let peer_spawn = [4.5, 0.0, -0.72]
if !host {
    let host_spawn = spawn
    spawn = peer_spawn
    peer_spawn = host_spawn
}
local.root.update_transform(spawn)
if use_desktop && !use_xr {
    // As the Subway Station: Input drives the player's root; looking up and
    // down pitches the head target.
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
        local.locomotion
    }
} else { local.locomotion }
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
    PointerLock.new() { name = "radio_tower_pointer_lock" }
}
if use_xr {
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })
}

let layout = radio_tower_layout()
layout.viewer = fn() { return local.head.world_trs().translation }
let pond = fountain_pond(fountain_night_look(moon), layout)
pond.root
fall_respawn("radio_tower_fall_respawn", { min_x = 3.0 max_x = 6.0 min_z = -1.0 max_z = 1.0 }, 0.0, 25.0)

let health = shared_player_health(socket)
health.root
let blank = { set_health = fn(value) {} }
health.bind(local.health, blank, null)
let down = player_down_hooks(local, null)
let respawn_events = T { name = "radio_tower_respawn_events" }
respawn_events
let respawn = after_seconds(respawn_events, 30.0, "Respawn")
respawn_events.attach(respawn)
on(respawn_events, "DataEvent", fn(event) {
    if event != "Respawn" { return }
    down.up()
    if local.velocity { local.velocity.reset() }
    local.root.update_transform(spawn)
    health.reset()
})
health.bind_death(fn(local_player) {
    if local_player { down.down() respawn.play() }
})
fn rocket_splash(point) {
    // The launcher replays each impact on both machines.
    let at = local.head.world_trs().translation
    let dx = at[0] - point[0]
    let dy = at[1] - point[1]
    let dz = at[2] - point[2]
    if dx * dx + dy * dy + dz * dz <= 9.0 { health.local_hit(6.0) }
}
let stock = shared_ammo_stock(socket, host, 300.0, 2.0)
let armory = radio_tower_armory(layout, socket, rank, stock, health, rocket_splash)
armory.root
if use_desktop { armory.bind_pointer(query("[name='local_desktop_pointer']")) }
if use_xr {
    armory.bind_pointer(query("#local_left_pointer"))
    armory.bind_pointer(query("#local_right_pointer"))
}
ship_input_controller(false, armory.grips, armory.pistols, null)
// Flying takes a rocket round, red or silver, on each thigh (silver ones
// fly faster), as in the Subway Station.
let xr_gamepad = query("#local_xr_locomotion")
if xr_gamepad { require_leg_rockets_for_flight(local.root, xr_gamepad, local.health) }

let station = radio_tower_station({ player = local socket = socket host = host rank = rank
    on_local_shot = fn() { health.local_hit(0.4) }
    bind_item = fn(item) {
        if use_desktop { item.bind_pointer(query("#local_desktop_pointer")) }
        if use_xr {
            item.bind_pointer(query("#local_left_pointer"))
            item.bind_pointer(query("#local_right_pointer"))
        }
    }
})

let players = peer_players({
    net = net socket = socket remote_port = remote_port local = local use_xr = use_xr use_desktop = use_desktop
    remote_avatar = "mitten" remote_spawn = peer_spawn blend_root = true
    on_status = fn(text) { print("[radio-tower] " + text) }
    on_remote = fn(remote) { health.bind(local.health, remote.health, remote.hit_zone) }
    on_remote_removed = fn() { health.bind(local.health, blank, null) }
    on_connect = fn(group, address) {
        health.connect(group, address)
        armory.connect(group, address)
        station.connect(group, address)
    }
    on_disconnect = fn() {
        health.disconnect()
        armory.disconnect()
        station.disconnect()
    }
})
players.root
on_global("FrameTick", fn(event) {
    players.tick(event.dt_sec)
    stock.tick(event.dt_sec)
})

let panels = player_dock({
    prefix = "radio_tower" at = spawn yaw = Math.pi / 2.0 local = local use_xr = use_xr use_desktop = use_desktop
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root

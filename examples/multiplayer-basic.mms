// View flags: Dan keeps these defaults. Rei sets XR=true and desktop=false locally.
// Network role is separate: Rei launches as host, Dan as client (commands below).
let use_xr = false
let use_desktop = true

import { f32, vec3, vec4 } from "types"
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { gohei_black_spring } from "../assets/components/paper_craft/gohei_black_spring.mms"
import { shared_grabbable } from "../assets/components/network/shared_grabbable.mms"
import { settings_dock } from "../assets/components/ui/settings_dock.mms"
import { pool_tile_material } from "../assets/components/materials/pool_tiles.mms"
import { ceramic_box } from "../assets/components/buildings/pool_building.mms"
import { kawaii_twilight_sky } from "../assets/components/backgrounds/kawaii-twilight-sky.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"

// Two-player LAN/loopback multiplayer: one host, one client, same arena.
// The host owns physics (the bouncing ball); each player owns their own pose.
// No interpolation yet, so remote motion steps at the 20 Hz send rate.
//
//   MITTENS_MULTIPLAYER_ROLE=host   MITTENS_MULTIPLAYER_NAME=rei cargo run --release -- load examples/multiplayer-basic.mms
//   MITTENS_MULTIPLAYER_ROLE=client MITTENS_MULTIPLAYER_NAME=dan cargo run --release -- load examples/multiplayer-basic.mms
//
// Across machines: the host binds 0.0.0.0:7010 by default; the client sets
// MITTENS_MULTIPLAYER_ADDR=<host-ip>:7010 (numeric address, UDP port open on the host).
// Desktop: WASD + right-drag to move/look; E kicks the ball. XR: tracked head/hands
// and gamepad locomotion. XR-only mode creates no winit window or Camera3D.

let net = MultiplayerSession.from_env() {}
net

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
// Eye/blink clip timestamps below use seconds converted to beats.
Clock.bpm(120.0)
BGC.rgba(0.60, 0.48, 0.78, 1.0)
RenderGraph {
    EmissivePass {}
    Bloom { intensity(0.65) radius_ndc(0.035) emissive_scale(1.0) half_res(true) }
}
GraphicsSettings.bloom.toggle(false)
Raycastable.disabled() {
    Selectable.off()
    kawaii_twilight_sky({
        low_color = [1.0, 0.67, 0.78], low_point = -0.12,
        middle_color = [0.67, 0.53, 0.82], middle_point = 0.28,
        high_color = [0.60, 0.48, 0.78], high_point = 1.0,
        moon_direction = [-0.35, 0.30, -0.88]
    })
}
AL.rgb(0.30, 0.31, 0.36)
T.position(-0.4, 0.9, 0.5) { DL.color(1.0, 0.94, 0.86).intensity(1.2) }
T.position(0.6, 0.5, -0.4) { DL.color(0.62, 0.74, 1.0).intensity(0.35) }

let arena_half = 7.0
let ball_radius = 0.35

// Pool ceramic surfaces include static support colliders for planted feet.
let tiles = pool_tile_material()
T { name = "arena_floor"
    ceramic_box([0.0, -0.1, 0.0], [arena_half * 2.0, 0.2, arena_half * 2.0], [0.95, 0.95, 1.0], tiles)
}
for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
    ceramic_box([corner[0] * arena_half, 0.6, corner[1] * arena_half], [0.3, 1.2, 0.3], [0.72, 0.65, 0.85], tiles)
}

// Keep the reflected-camera side empty: the current mirror path can be blocked
// by geometry behind the plane. No backing; place beyond the floor and posts.
T.position(0.0, 1.5, -7.52).scale(6.0, 2.8, 1.0) {
    R.plane() { Mirror.quality(1024) { name = "multiplayer_mirror" } }
}

// Status board.
let status = Text { "connecting..." C.rgba(0.16, 0.17, 0.22, 1.0) }
T.position(-2.6, 3.4, -4.30).scale(0.22, 0.22, 0.22) { status }
let roster = { count = 0 }
fn show_status(line: str) {
    let role = "client"
    if net.is_host() { role = "host" }
    status.set_text(net.local_name() + " (" + role + ", peer " + net.peer_id() + ")\nremote players: " + roster.count + "\n" + line)
}

// Host simulates the ball. Clients bind its typed pose without a simulation writer.
let ball = T.position(0.0, 3.0, 0.0) {
    name = "ball"
    T.scale(ball_radius * 2.0, ball_radius * 2.0, ball_radius * 2.0) {
        R.sphere() { C.rgba(1.0, 0.62, 0.20, 1.0) EM.on() }
    }
}
let ball_velocity = Velocity { name = "ball_velocity" }
if net.is_host() { ball_velocity.attach(ball) Gravity.enabled(true) { ball_velocity } }
else { ball }


// Whole transforms travel through typed channels; every machine solves its own rigs.
let channel_port = 7011
let remote_port = 7012
if !net.is_host() { channel_port = 7012 remote_port = 7011 }
let socket = UdpSocket.bind("0.0.0.0:" + channel_port) {}
socket
let pose_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3 }

fn make_player(prefix: str, local_player: bool) -> any {
    return make_rooftop_player({
        prefix = prefix local_player = local_player avatar = "mitten"
        use_xr = use_xr use_desktop = use_desktop shield_mount = false relaxed_pose = false
    })
}

let local = make_player("local", true)
let remote = make_player("remote", false)
local.label.set_text(net.local_name())
let spawn_x = -1.5
if !net.is_host() { spawn_x = 1.5 }
local.root.update_transform([spawn_x, 0.0, 0.0])
remote.root.update_transform([-spawn_x, 0.0, 0.0])
if use_desktop && !use_xr {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
        local.locomotion
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
remote.root
if use_xr {
    let xr_calibration_file = XrSettings.floor.default_file()
    XrSettings.floor.set_correction_meters(XrSettings.floor.correction_meters({file = xr_calibration_file}))
    T.position(spawn_x - 1.28, 2.3, -1.5) {
        settings_dock({ prefix = "multiplayer", calibration_file = xr_calibration_file })
    }
}
let panels = player_dock({
    prefix = "arena" at = [spawn_x, 0.0, 0.0] local = local use_xr = use_xr use_desktop = use_desktop
    choices = [{ id = "mitten" label = "Mitten" }, { id = "flandre" label = "flandre" }]
    panels = ["avatar"]
})
panels.root

// Grab this cyan cube with the desktop pointer or either XR hand. The latest
// grab/release transition wins; simultaneous claims favor the client in this demo.
let shared_prop = T.position(0.0, 1.1, 0.0) {
    name = "shared_prop"
    Grabbable.to_hand(true) {}
    T.scale(0.25, 0.25, 0.25) {
        R.cube() { C.rgba(0.12, 0.85, 0.95, 1.0) Raycastable.enabled() }
    }
}
let grab_rank = 2
if net.is_host() { grab_rank = 1 }
let shared = shared_grabbable({ socket = socket name = "arena.prop.1" target = shared_prop rank = grab_rank })
shared.root
let gohei = gohei_black_spring("shared_gohei")
gohei.update_transform([1.1, 1.1, 0.0])
let shared_gohei = shared_grabbable({ socket = socket name = "arena.gohei.1" target = gohei rank = grab_rank })
shared_gohei.root
let shared_objects = [shared, shared_gohei]
let desktop_pointer = query("#local_desktop_pointer")
let left_pointer = query("#local_left_pointer")
let right_pointer = query("#local_right_pointer")
if desktop_pointer { local.watch_pointer(desktop_pointer, "desktop") }
if left_pointer { local.watch_pointer(left_pointer, "left") }
if right_pointer { local.watch_pointer(right_pointer, "right") }
for item in shared_objects {
    if desktop_pointer { item.bind_pointer(desktop_pointer) }
    if left_pointer { item.bind_pointer(left_pointer) }
    if right_pointer { item.bind_pointer(right_pointer) }
}
let links = { root = null head = null left = null right = null blink_left = null blink_right = null left_valid = null right_valid = null ball = null }
let channel_state = { ticks = 0.0 send_elapsed = 0.0 avatar_repeats = 0 }
let connection = { root = null avatar_group = null address = null }
let channel_groups = T { name = "channel_groups" }
channel_groups

fn publish(name: str, address: str, kind: any) -> any {
    let channel = socket.publish(name).to(address).type(kind)
    connection.root.attach(channel)
    return channel
}
fn receive_transform(group: any, name: str, address: str, target: any, space: str) {
    let channel = socket.subscribe(name).from(address).type(pose_type)
    let configured = channel.bind_transform(target, { space = space })
    group.attach(configured)
}

// The head and morph bindings follow the swapped body. The root and hand
// bindings keep their targets for the lifetime of the connection.
remote.on_avatar_changed(fn(head, model, choice) {
    if !connection.root { return }
    if connection.avatar_group { connection.avatar_group.remove_subtree() }
    let group = T { name = "peer_avatar_channels" }
    connection.root.attach(group)
    connection.avatar_group = group
    let address = connection.address
    receive_transform(group, "head", address, head, "local")
    let blink_left = socket.subscribe("blink.left").from(address).type(f32)
    group.attach(blink_left.bind_morph(model, "left_eye_blink"))
    let blink_right = socket.subscribe("blink.right").from(address).type(f32)
    group.attach(blink_right.bind_morph(model, "right_eye_blink"))
})
local.on_avatar_changed(fn(head, model, choice) { channel_state.avatar_repeats = 4 })

on(net, "MultiplayerMessage", fn(event) {
    if event.name == "avatar" {
        remote.select_avatar(event.text, fn(message, success) {
            if success == false { show_status(message) }
        })
    }
})

on(net, "MultiplayerConnected", fn(event) { show_status("connected; waiting for typed channels") })
on(net, "MultiplayerPeerJoined", fn(event) {
    remote.label.set_text(event.name)
    let ip = net.peer_ip(event.peer_id)
    if !ip { return }
    if connection.root { connection.root.remove_subtree() }
    let group = T { name = "peer_channels" }
    channel_groups.attach(group)
    connection.root = group
    let address = ip + ":" + remote_port
    connection.address = address
    connection.avatar_group = null
    channel_state.avatar_repeats = 4
    for item in shared_objects { item.connect(group, address) }
    links.root = publish("root", address, pose_type)
    links.head = publish("head", address, pose_type)
    links.left = publish("left-hand", address, pose_type)
    links.right = publish("right-hand", address, pose_type)
    links.blink_left = publish("blink.left", address, f32)
    links.blink_right = publish("blink.right", address, f32)
    links.left_valid = publish("left-hand.valid", address, f32)
    links.right_valid = publish("right-hand.valid", address, f32)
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
    if net.is_host() { links.ball = publish("ball", address, pose_type) }
    else { receive_transform(group, "ball", address, ball, "world") }
    roster.count = 1
    show_status(event.name + " joined; typed pose and face channels")
})
on(net, "MultiplayerPeerLeft", fn(event) {
    for item in shared_objects { item.disconnect() }
    if connection.root { connection.root.remove_subtree() connection.root = null }
    connection.avatar_group = null
    links.root = null
    roster.count = 0
    show_status(event.name + " left; holding last received pose")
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
    channel_state.send_elapsed = channel_state.send_elapsed + event.dt_sec
    if channel_state.send_elapsed < 0.05 { return }
    channel_state.send_elapsed = 0.0
    if connection.root && channel_state.avatar_repeats > 0 {
        net.send("avatar", local.avatar_id())
        channel_state.avatar_repeats = channel_state.avatar_repeats - 1
    }
    if links.root && links.root.ready() {
        links.root.write(local.root.world_trs())
        if links.head.ready() { links.head.write(local.head.trs()) }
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
        if links.ball && links.ball.ready() { links.ball.write(ball.world_trs()) }
    }
})


fn kick(sender: f32) {
    let side = 1.5
    if sender == 1 { side = -1.5 }
    ball_velocity.translate_world([side, 6.5, -1.0])
}

if net.is_host() {
    ball_velocity.translate_world([2.0, 0.0, 1.2])
    // Minimal hand-rolled bounce: floor restitution and arena walls.
    on_global("FrameTick", fn(event) {
        let p = ball.translation()
        let v = ball_velocity.linear()
        let dx = 0.0
        let dy = 0.0
        let dz = 0.0
        if p[1] < ball_radius && v[1] < 0.0 { dy = -1.85 * v[1] }
        if p[0] > arena_half - ball_radius && v[0] > 0.0 { dx = -2.0 * v[0] }
        if p[0] < ball_radius - arena_half && v[0] < 0.0 { dx = -2.0 * v[0] }
        if p[2] > arena_half - ball_radius && v[2] > 0.0 { dz = -2.0 * v[2] }
        if p[2] < ball_radius - arena_half && v[2] < 0.0 { dz = -2.0 * v[2] }
        if dx != 0.0 || dy != 0.0 || dz != 0.0 { ball_velocity.translate_world([dx, dy, dz]) }
    })
    // Client intents arrive as app messages; the host decides what happens.
    on(net, "MultiplayerMessage", fn(event) {
        if event.name == "kick" { kick(event.sender) }
    })
}

on_global("KeyDown", fn(event) {
    if event.code == "KeyE" {
        if net.is_host() { kick(1) } else { net.send("kick", "") }
    }
})

// puppy-room.mms
//
// The puppy room (docs/task/puppy-room-scene.md): a pink princess bedroom,
// entered from a dim beige hallway. Its door is a little open: grip it to
// swing it, and the light it lets into the hall follows. Built up slowly;
// for now the shell, windows, door, bed, bears and the street outside, and
// down the hall to the right, two open-air pool rooms. A room graph draws
// your room and its neighbours.
//
// View flags: XR by default; MITTENS_VIEW=desktop (or flat) for a desktop
// window (WASD, Shift runs, mouse look; Escape frees the pointer, a click
// takes it again; V toggles the camera view).
//
// Multiplayer: with no flags this machine hosts and others can join. The
// other player runs with MITTENS_MULTIPLAYER_ROLE=client and
// MITTENS_MULTIPLAYER_ADDR=<host ip>:7010 (docs/how_to/multiplayer.md).
// Gameplay uses UDP 7051 (host) and 7052 (client).
let use_xr = true
let use_desktop = false
let requested_view = Env.get("MITTENS_VIEW")
if requested_view == "desktop" || requested_view == "flat" {
    use_xr = false
    use_desktop = true
}

import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { peer_players } from "../assets/components/network/peer_players.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"
import { puppy_room } from "../assets/components/rooms/puppy_room/puppy_room.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }

// Low ambient: the hall's ends fade to near black; the room has its lights.
BGC.rgba(0.02, 0.02, 0.03, 1.0)
AL.rgb(0.035, 0.03, 0.04)

let net = MultiplayerSession.from_env() {}
net
let channel_port = 7051
let remote_port = 7052
if !net.is_host() { channel_port = 7052 remote_port = 7051 }
let socket = UdpSocket.bind("0.0.0.0:" + channel_port) {}
socket
on_global("UdpState", fn(event) { if event.message != "" { print("[puppy-room] channel: " + event.message) } })

let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 120.0 voice_level = voice_level
    mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
})
local.label.set_text(net.local_name())

let room = puppy_room(local.root, null)
room.sky
room.root

let spawn = room.spawn
let peer_spawn = room.peer_spawn
if !net.is_host() {
    spawn = room.peer_spawn
    peer_spawn = room.spawn
}
local.root.update_transform(spawn)
if use_desktop && !use_xr {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
        local.locomotion
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
    PointerLock.new() { name = "puppy_room_pointer_lock" }
}
if use_xr {
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })
}

fall_respawn("puppy_room_fall_respawn", { min_x = spawn[0] - 0.3 max_x = spawn[0] + 0.3
    min_z = spawn[2] - 0.3 max_z = spawn[2] + 0.3 }, 0.0, 25.0)

// The Panels dock, tucked in the hall's left leg by the spawn: avatar,
// mirror, input, humanoid (height and floor), graphics and network.
let panels = player_dock({
    prefix = "puppy_room" at = room.dock_at yaw = room.dock_yaw local = local use_xr = use_xr use_desktop = use_desktop
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root

let players = peer_players({
    net = net socket = socket remote_port = remote_port local = local use_xr = use_xr use_desktop = use_desktop
    remote_spawn = peer_spawn on_status = fn(text) { print("[puppy-room] " + text) }
    blend_root = true
    on_connect = fn(group, address) { room.door.connect(socket, group, address) }
    on_disconnect = fn() { room.door.disconnect() }
})
players.root
on_global("FrameTick", fn(event) {
    players.tick(event.dt_sec)
    room.door.tick(event.dt_sec)
    room.tick(event.dt_sec)
})

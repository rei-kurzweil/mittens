import { make_rooftop_player } from "./characters/rooftop_player.mms"
import { player_dock } from "./ui/player_dock.mms"
import { peer_players } from "./network/peer_players.mms"
import { voice_controls } from "./network/voice_controls.mms"
import { shared_mounts } from "./network/shared_mounts.mms"

// Everything a scene needs to be walked around in, alone or with one other
// player: the local player (make_rooftop_player), its desktop or XR controls,
// the microphone, the Panels dock by the spawn and, when asked for on the
// command line, the session, the other player and voice chat. The scene brings
// its own light and something solid to stand on, and no camera or XR of its
// own.
//
//   let player = multiplayer_player({ name = "my_scene", spawn = [0.0, 0.0, 4.0] })
//
//   MITTENS_VIEW=desktop (or flat)        a window, instead of XR
//   MITTENS_MULTIPLAYER_ROLE=host|client  play together; unset is single
//                                         player: no socket, no voice sent
//   MITTENS_MULTIPLAYER_ADDR=<ip>:7010    the host, on the client
//   MITTENS_MULTIPLAYER_NAME=<name>
//
// Players face -Z; the client starts 1.2 m to the host's right.
//
// Only the players are shared. Put other things in a ReplicationScope, each with
// a Replicated under its transform. What still has its own networking, with
// connect(group, address) and disconnect() (a pickup truck, a
// shared_grabbable), goes to share(), given this player's `socket` and `rank`.
// Both are there in single player too (the
// socket null, which such things take as not shared), so a scene is written
// once.
//
// options:
//   name (names the dock, and log lines), spawn (the host's, on the floor),
//   camera_far, avatar ("mitten"), choices ([{ id, label }], the avatars the
//   dock offers), net (a MultiplayerSession already in the scene, used
//   instead of the environment's), port (the host's channel port; the client's is the
//   next one), view ("desktop" or "xr", instead of MITTENS_VIEW)
// Returns { local, use_xr, use_desktop, spawn (this player's), panels (the
//   dock), networked, net, socket, rank (1 host, 2 client), players
//   (peer_players), share(item), mounts (a shared_mounts with both players'
//   hands and equipment slots, for shared weapons) }; net, socket and players are null in single
//   player.
type MultiplayerPlayerOptions = {
    name: str
    spawn: vec3
    camera_far?: f32   // default 120.0
    avatar?: str       // default "mitten"
    choices?: any      // default Mitten, Miku, Succubus, Flandre
    net?: any
    port?: f32         // default 7061
    view?: str         // default MITTENS_VIEW
}

let SIDE_BY_SIDE = 1.2
// Both players' hands and equipment slots, as shared frames: this plus 10 for
// each rank, on both machines.
let SLOT_IDS = 1000

export fn multiplayer_player(options: MultiplayerPlayerOptions) -> any {
    let name = options.name
    let requested_view = Env.get("MITTENS_VIEW")
    if options["view"] != null { requested_view = options.view }
    let use_desktop = requested_view == "desktop" || requested_view == "flat"
    let use_xr = !use_desktop
    let camera_far = 120.0
    if options["camera_far"] != null { camera_far = options.camera_far }
    let avatar = "mitten"
    if options["avatar"] != null { avatar = options.avatar }
    let choices = [
        { id = "mitten", label = "Mitten" }, { id = "miku", label = "Miku" },
        { id = "succubus", label = "Succubus" }, { id = "flandre", label = "Flandre" },
    ]
    if options["choices"] != null { choices = options.choices }
    let port = 7061
    if options["port"] != null { port = options.port }

    RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
    if use_xr { XR.on() } else { XR.off() }

    // Things that connect when the other player joins, and the channel group
    // and address while they're here.
    let shared = { items = [], group = null, address = null }
    let session = { net = null, socket = null, players = null, rank = 1 }
    let networked = options["net"] != null || Env.get("MITTENS_MULTIPLAYER_ROLE") != ""
    let spawn = options.spawn
    let peer_spawn = [spawn[0] + SIDE_BY_SIDE, spawn[1], spawn[2]]
    let remote_port = port + 1
    if networked {
        if options["net"] != null {
            session.net = options.net
        } else {
            let from_env = MultiplayerSession.from_env() {}
            from_env
            session.net = from_env
        }
        if !session.net.is_host() {
            session.rank = 2
            remote_port = port
            port = port + 1
            spawn = peer_spawn
            peer_spawn = options.spawn
        }
        let socket = UdpSocket.bind("0.0.0.0:" + port) {}
        socket
        session.socket = socket
        on_global("UdpState", fn(event) {
            if event.message != "" { print("[" + name + "] channel: " + event.message) }
        })
    }

    let microphone = AudioInput {}
    let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
    if networked {
        let voice = VoiceChat.from(microphone) {}
        voice
        voice_controls(voice, name)
    }

    let local = make_rooftop_player({
        prefix = "local", local_player = true, avatar = avatar, use_xr = use_xr, use_desktop = use_desktop
        camera_far = camera_far, voice_level = voice_level
        mouth_tuning = { center_rms = 0.0475, range_rms = 0.085, amount = 1.0 }
        opaque_bucket = "near"
    })
    local.root.update_transform(spawn)
    let mounts = shared_mounts()
    local.share_equipment(mounts, SLOT_IDS + 10 * session.rank)
    if use_desktop {
        I.speed(2.0) {
            name = "local_desktop_locomotion"
            InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
            local.locomotion
        }
        PointerLock() { name = name + "_pointer_lock" }
    } else {
        local.locomotion
    }

    if networked {
        local.label.set_text(session.net.local_name())
        let players = peer_players({
            net = session.net, socket = session.socket, remote_port = remote_port, local = local
            use_xr = use_xr, use_desktop = use_desktop, remote_spawn = peer_spawn, blend_root = true, voice = true
            on_status = fn(text: str) { print("[" + name + "] " + text) }
            on_remote = fn(remote: any) { remote.share_equipment(mounts, SLOT_IDS + 10 * (3 - session.rank)) }
            on_connect = fn(group: any, address: str) {
                shared.group = group
                shared.address = address
                for item in shared.items { item.connect(group, address) }
            }
            on_disconnect = fn() {
                shared.group = null
                shared.address = null
                for item in shared.items { item.disconnect() }
            }
        })
        players.root
        session.players = players
        on_global("FrameTick", fn(event) { players.tick(event.dt_sec) })
    }

    let panels = player_dock({
        prefix = name, at = spawn, local = local, use_xr = use_xr, use_desktop = use_desktop, choices = choices
    })
    panels.root

    // Connects the item now if the other player is already here.
    fn share(item: any) {
        if !networked { return }
        shared.items.push(item)
        if shared.group { item.connect(shared.group, shared.address) }
    }

    return {
        local = local, use_xr = use_xr, use_desktop = use_desktop, spawn = spawn, panels = panels
        networked = networked, net = session.net, socket = session.socket, rank = session.rank
        players = session.players, share = share, mounts = mounts
    }
}

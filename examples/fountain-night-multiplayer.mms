// fountain-night-multiplayer.mms
//
// fountain-night-motion-blending.mms for two players, flat or XR: the night
// fountains and the motion blending diagram, with the other player's Mitten
// over the network (peer_players.mms, root/head/hands at 20 Hz). A light
// scene for benchmarking two players on one machine, where the Subway
// Station may simply be too heavy, and for smoke-testing motion blending
// on a real peer: the other player's root moves smoothly between its
// 20 Hz updates (a MotionBlend fed by the sender's MotionProbe). B switches
// between blended and raw (each update shown as it arrives), to compare;
// walk the other player about and watch them from this one.
//
// View flags: XR by default; MITTENS_VIEW=desktop (or flat) for a desktop
// window (WASD, Shift runs, mouse look; Escape frees the pointer, a click
// takes it again; V toggles the camera view). Session flags as the Subway
// Station's: MITTENS_MULTIPLAYER_ROLE=host|client, MITTENS_MULTIPLAYER_ADDR,
// MITTENS_MULTIPLAYER_NAME. Two flat players on one machine:
//
//   MITTENS_VIEW=desktop MITTENS_PROFILE=1 MITTENS_MULTIPLAYER_ROLE=host \
//     MITTENS_MULTIPLAYER_NAME=host cargo run --release -- \
//     load examples/fountain-night-multiplayer.mms 2>&1 | tee host.log
//   MITTENS_VIEW=desktop MITTENS_PROFILE=1 MITTENS_MULTIPLAYER_ROLE=client \
//     MITTENS_MULTIPLAYER_NAME=client cargo run --release -- \
//     load examples/fountain-night-multiplayer.mms 2>&1 | tee client.log
//
// (The client's MITTENS_MULTIPLAYER_ADDR defaults to the host on this machine.)
//
// (Two XR sessions on one machine don't work: the runtime stops the first.)
//
// Voice chat: your microphone goes to the other player while you speak
// (voice activation) and theirs plays from their Mitten. M mutes and
// unmutes on desktop. MITTENS_VOICE_STATS=1 prints codec and network
// numbers every 2 s. Voice uses UDP 7015 on the host and 7016 on the
// client, both ways. Two players on one machine hear each other through
// the same microphone, so use headphones.
let use_xr = true
let use_desktop = false
let requested_view = Env.get("MITTENS_VIEW")
if requested_view == "desktop" || requested_view == "flat" {
    use_xr = false
    use_desktop = true
}
let chosen_view = "xr"
if use_desktop { chosen_view = "desktop" }
print("[fountain-night-multiplayer] MITTENS_VIEW='" + requested_view + "', running " + chosen_view)

import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { peer_players } from "../assets/components/network/peer_players.mms"
import { fountain_pond, fountain_night_look } from "../assets/components/dreams_of_fountains_world.mms"
import { lilac_night_sky } from "../assets/components/backgrounds/lilac_night_sky.mms"
import { kawaii_stars_glow } from "../assets/components/backgrounds/kawaii_stars_glow.mms"
import { motion_blending_diagram } from "../assets/components/motion_blending_board.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }

// The night, as fountain-night-motion-blending.mms.
let MOON_AZIMUTH = Math.pi * 200.0 / 180.0
let MOON_ELEVATION = Math.pi * 24.0 / 180.0
let MOON = [Math.cos(MOON_ELEVATION) * Math.cos(MOON_AZIMUTH), Math.sin(MOON_ELEVATION),
    -Math.cos(MOON_ELEVATION) * Math.sin(MOON_AZIMUTH)]
BGC.rgba(0.02, 0.025, 0.07, 1.0)
lilac_night_sky({ moon_direction = MOON })
let stars = kawaii_stars_glow({})
stars.root
AL.rgb(0.12, 0.12, 0.24)
T.position(MOON[0] * 10.0, MOON[1] * 10.0, MOON[2] * 10.0) { DL { intensity(0.9) color(0.55, 0.68, 1.0) } }
T.position(-MOON[0] * 10.0, 7.0, -MOON[2] * 10.0) { DL { intensity(0.55) color(0.80, 0.56, 1.0) } }

let pond = fountain_pond(fountain_night_look(MOON))
pond.root

motion_blending_diagram([1.8, 1.6, 4.0], [4.5, 1.6, 0.0]).root

// The session: each machine sends its own player; channels go over one UDP
// socket (ports apart from the Subway Station's, so both can be tried
// without clashing).
let net = MultiplayerSession.from_env() {}
net
let channel_port = 7021
let remote_port = 7022
if !net.is_host() { channel_port = 7022 remote_port = 7021 }
let socket = UdpSocket.bind("0.0.0.0:" + channel_port) {}
socket
on_global("UdpState", fn(event) { if event.message != "" { print("[fountain-night-multiplayer] channel: " + event.message) } })

// You: a Mitten (voice drives the mouth) on the walkway facing the fountain
// (-x), the host a little to the left of the other player.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
let voice = VoiceChat.from(microphone) {}
voice
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 120.0 voice_level = voice_level mouth_tuning = mouth_tuning
})
local.label.set_text(net.local_name())
let spawn = [4.5, 0.0, 0.7]
let peer_spawn = [4.5, 0.0, -0.7]
if !net.is_host() {
    spawn = peer_spawn
    peer_spawn = [4.5, 0.0, 0.7]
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
if use_xr { XR.on() } else { XR.off() }
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
    on_global("KeyUp", fn(event) {
        if event.code != "KeyM" { return }
        voice.set_muted(!voice.is_muted())
        let state = "on"
        if voice.is_muted() { state = "muted" }
        print("[fountain-night-multiplayer] microphone " + state)
    })
    PointerLock.new() { name = "fountain_pointer_lock" }
}
if use_xr {
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })
}

fall_respawn("fountain_fall_respawn", { min_x = 3.0 max_x = 6.0 min_z = -1.0 max_z = 1.0 }, 0.0, 25.0)

let players = peer_players({
    net = net socket = socket remote_port = remote_port local = local use_xr = use_xr use_desktop = use_desktop
    remote_spawn = peer_spawn on_status = fn(text) { print("[fountain-night-multiplayer] " + text) }
    blend_root = true voice = true
})
let root_blending = { on = true }
on_global("KeyUp", fn(event) {
    if event.code != "KeyB" { return }
    root_blending.on = !root_blending.on
    players.set_root_blending(root_blending.on)
    let mode = "raw (each update as it arrives)"
    if root_blending.on { mode = "blended" }
    print("[fountain-night-multiplayer] other player's root: " + mode)
})
players.root
on_global("FrameTick", fn(event) { players.tick(event.dt_sec) })

// The Panels dock by the spawn, turned to face the fountain.
let panels = player_dock({
    prefix = "fountain" at = spawn yaw = Math.pi / 2.0 local = local use_xr = use_xr use_desktop = use_desktop
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root

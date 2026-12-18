// dreams-of-fountains.mms
//
// A lathed three-tier fountain in a reflecting pond, on floating platforms
// joined by trusses (assets/components/dreams_of_fountains_world.mms), at
// dawn: a low gold sun rakes across everything at 45 degrees to the grid,
// and the trusses between the towers glow gold along their sunlit bars.
// The night version is examples/fountain-night-motion-blending.mms.
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { sunrise_sky } from "../assets/components/backgrounds/mountain_sunrise.mms"
import { fountain_pond, fountain_dawn_look } from "../assets/components/dreams_of_fountains_world.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"

// View flags: XR-only by default. Set use_desktop = true (and use_xr = false)
// for the desktop camera instead.
let use_xr = true
let use_desktop = false
// Webcam legs: start tools/mediapipe/run.sh (or run-web.sh) first, then set
// this true. The headset keeps head, body and arms; the camera drives the legs.
let webcam_legs = true 
// Voice loopback: hear your own microphone after an Opus encode and decode,
// the voice chat path (docs/task/voice-chat-system.md). Use headphones; the
// console prints codec cost, bitrate, losses and playback queue every 2 s.
let voice_loopback = false

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
// Dawn: a low gold sun, SUN_ELEVATION up and SUN_AZIMUTH round from +x
// toward -z, so it strikes the axis-aligned blocks at 45 degrees rather than
// square on (try Math.pi * 80.0 / 180.0 for one face lit hard and its
// neighbour grazed). It shines from behind your right shoulder at the spawn,
// lighting the faces of the blocks you see in the pond. A faint blue sky fill
// from the opposite side, and the sunrise sky with its sun along SUN.
let SUN_AZIMUTH = Math.pi / 4.0
let SUN_ELEVATION = Math.pi * 14.0 / 180.0
let SUN = [Math.cos(SUN_ELEVATION) * Math.cos(SUN_AZIMUTH), Math.sin(SUN_ELEVATION),
    -Math.cos(SUN_ELEVATION) * Math.sin(SUN_AZIMUTH)]
// Golden rather than lilac: a brown-gold zenith, gold above the horizon,
// amber clouds. The clear colour behind it matches the horizon.
BGC.rgba(0.95, 0.72, 0.50, 1.0)
sunrise_sky(SUN, {
    zenith_color = [0.56, 0.40, 0.26] zenith_point = 0.85
    upper_color = [0.98, 0.70, 0.40] upper_point = 0.25
    horizon_color = [1.0, 0.80, 0.58] sun_horizon_color = [1.0, 0.52, 0.22]
    glow_color = [1.0, 0.78, 0.40] cloud_color = [0.98, 0.78, 0.58]
    below_color = [0.80, 0.58, 0.42]
})
AL.rgb(0.28, 0.27, 0.38)
T.position(SUN[0] * 10.0, SUN[1] * 10.0, SUN[2] * 10.0) { DL { intensity(1.35) color(1.0, 0.70, 0.42) } }
T.position(-SUN[0] * 10.0, 6.0, -SUN[2] * 10.0) { DL { intensity(0.25) color(0.55, 0.66, 1.0) } }

let pond = fountain_pond(fountain_dawn_look(SUN))
pond.root

// You: a Mitten (voice drives the mouth), on the walkway in the central
// platform's +x half, 8.5 m from the fountain, facing it (-x).
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
if voice_loopback { AudioOutput.flat() { AudioStream.voice_loopback(microphone) } }
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
let legs_sidecar = null
if webcam_legs { legs_sidecar = "127.0.0.1:7301" }
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 120.0 voice_level = voice_level mouth_tuning = mouth_tuning
    mediapipe_legs = legs_sidecar
})
let spawn = [4.5, 0.0, 0.0]
local.root.update_transform(spawn)
if use_desktop && !use_xr {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() }
        local.root
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
}
if use_xr {
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })
}

// Falling off any platform puts you back by the spawn.
fall_respawn("fountain_fall_respawn", { min_x = 3.0 max_x = 6.0 min_z = -1.0 max_z = 1.0 }, 0.0, 25.0)

// The Panels dock by the spawn, turned to face the fountain: avatar, mirror,
// input, humanoid (height and floor), graphics and network.
let panels = player_dock({
    prefix = "fountain" at = spawn yaw = Math.pi / 2.0 local = local use_xr = use_xr use_desktop = use_desktop
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root

// splats-of-dreams.mms
//
// A lathed three-tier fountain in a reflecting pond, on floating platforms
// joined by trusses (assets/components/dreams_of_fountains_world.mms), at
// dawn: a low gold sun rakes across everything at 45 degrees to the grid,
// and the trusses between the towers glow gold along their sunlit bars.
// Sunlit Gaussian clouds replace the sunrise shader’s painted cloud layer.
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { gaussian_clouds } from "../assets/components/backgrounds/gaussian_clouds.mms"
import { sunrise_sky } from "../assets/components/backgrounds/mountain_sunrise.mms"
import { fountain_pond, fountain_dawn_look } from "../assets/components/dreams_of_fountains_world.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"

// XR by default. Set MITTENS_VIEW=desktop to preview in a window.
let view = Env.get("MITTENS_VIEW")
let use_desktop = view == "desktop" || view == "flat"
let use_xr = !use_desktop
let webcam_legs = use_xr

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
let SUN_COLOR = [1.0, 0.70, 0.42]
// The sky carries the sun disc and horizon. The cloud banks are world-space
// billboards, with the same sun direction as the trusses and pond scene.
BGC.rgba(0.95, 0.72, 0.50, 1.0)
sunrise_sky(SUN, {
    zenith_color = [0.56, 0.40, 0.26] zenith_point = 0.85
    upper_color = [0.98, 0.70, 0.40] upper_point = 0.25
    horizon_color = [1.0, 0.80, 0.58] sun_horizon_color = [1.0, 0.52, 0.22]
    glow_color = [1.0, 0.78, 0.40] cloud_strength = 0.0
    below_color = [0.80, 0.58, 0.42]
})
AL.rgb(0.28, 0.27, 0.38)
T.position(SUN[0] * 10.0, SUN[1] * 10.0, SUN[2] * 10.0) { DL { intensity(1.35) color(SUN_COLOR[0], SUN_COLOR[1], SUN_COLOR[2]) } }
T.position(-SUN[0] * 10.0, 6.0, -SUN[2] * 10.0) { DL { intensity(0.25) color(0.55, 0.66, 1.0) } }

// Rounded banks on the cooler side get gold on their sun-facing puffs.
gaussian_clouds([
    [-40.0,  9.0,  -7.0, 19.0],
    [-46.0, 13.0,  16.0, 22.0],
    [-30.0, 10.5, -28.0, 16.0],
], {
    light_direction = SUN light_color = [1.0, 0.90, 0.68] ambient_color = [0.93, 0.89, 0.82]
    ambient = 0.57 opacity = 0.70 splats_per_bank = 52.0 directional_gain = 0.73
})
// Wider, more transparent banks carry the golden dawn across the sun side.
gaussian_clouds([
    [ -7.0,  8.5, -37.0, 21.0],
    [ 19.0,  9.5, -45.0, 24.0],
    [ 51.0, 15.5, -22.0, 29.0],
    [ 21.0, 10.0,  33.0, 20.0],
], {
    light_direction = SUN light_color = [1.0, 0.88, 0.58] ambient_color = [1.0, 0.85, 0.65]
    ambient = 0.58 opacity = 0.43 splats_per_bank = 46.0 splat_size = 1.16
    falloff = 4.4 directional_gain = 1.45 seed = 81.0
})

let pond = fountain_pond(fountain_dawn_look(SUN))
pond.root

// You: a Mitten (voice drives the mouth), on the walkway in the central
// platform's +x half, 8.5 m from the fountain, facing it (-x).
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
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
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
        local.locomotion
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

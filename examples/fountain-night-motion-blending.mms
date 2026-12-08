// fountain-night-motion-blending.mms
//
// Dreams of Fountains at night (assets/components/dreams_of_fountains_world.mms
// in its night look): a navy sky, lilac at the horizon away from a crescent
// moon (lilac_night_sky.mms), glowing yellow kawaii stars that twinkle
// (kawaii_stars_glow.mms), blue moonlight from behind the fountain and a
// lilac fill from your side, so faces turn blue or lilac with their angle.
//
// On the grass to your left floats a live diagram of the multiplayer motion
// blending proposal (assets/components/motion_blending_board.mms, which says
// what each lane shows).
//
// XR only: your Mitten and the Panels dock, as in dreams-of-fountains. For
// two players, flat or XR, see fountain-night-multiplayer.mms.
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { fountain_pond, fountain_night_look } from "../assets/components/dreams_of_fountains_world.mms"
import { lilac_night_sky } from "../assets/components/backgrounds/lilac_night_sky.mms"
import { kawaii_stars_glow } from "../assets/components/backgrounds/kawaii_stars_glow.mms"
import { motion_blending_diagram } from "../assets/components/motion_blending_board.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"

RendererSettings { window_visible(false) window_size(1280, 800) }

// The moon: low behind the fountain from the spawn (toward -x, a little
// toward +z), so it shows above the towers and in the pond. Azimuth runs
// from +x toward -z, as the dawn scene's sun does.
let MOON_AZIMUTH = Math.pi * 200.0 / 180.0
let MOON_ELEVATION = Math.pi * 24.0 / 180.0
let MOON = [Math.cos(MOON_ELEVATION) * Math.cos(MOON_AZIMUTH), Math.sin(MOON_ELEVATION),
    -Math.cos(MOON_ELEVATION) * Math.sin(MOON_AZIMUTH)]
BGC.rgba(0.02, 0.025, 0.07, 1.0)
lilac_night_sky({ moon_direction = MOON })
let stars = kawaii_stars_glow({})
stars.root
AL.rgb(0.12, 0.12, 0.24)
// Blue moonlight; a lilac fill from the opposite side, higher up.
T.position(MOON[0] * 10.0, MOON[1] * 10.0, MOON[2] * 10.0) { DL { intensity(0.9) color(0.55, 0.68, 1.0) } }
T.position(-MOON[0] * 10.0, 7.0, -MOON[2] * 10.0) { DL { intensity(0.55) color(0.80, 0.56, 1.0) } }

let pond = fountain_pond(fountain_night_look(MOON))
pond.root

// The diagram, on the grass to your left from the spawn.
motion_blending_diagram([1.8, 1.6, 4.0], [4.5, 1.6, 0.0]).root

// ---------------------------------------------------------------------------
// You: a Mitten (voice drives the mouth), on the walkway 8.5 m from the
// fountain, facing it (-x), with the diagram to your left.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = true use_desktop = false
    camera_far = 120.0 voice_level = voice_level mouth_tuning = mouth_tuning
})
let spawn = [4.5, 0.0, 0.0]
local.root.update_transform(spawn)
local.locomotion
XR.on()
on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })

// Falling off any platform puts you back by the spawn.
fall_respawn("fountain_fall_respawn", { min_x = 3.0 max_x = 6.0 min_z = -1.0 max_z = 1.0 }, 0.0, 25.0)

// The Panels dock by the spawn, turned to face the fountain.
let panels = player_dock({
    prefix = "fountain" at = spawn yaw = Math.pi / 2.0 local = local use_xr = true use_desktop = false
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root

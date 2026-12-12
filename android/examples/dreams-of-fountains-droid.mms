// Dreams of Fountains for the Android host. The pond reflects an analytic
// sunrise through the wave-grid material, with no environment capture.
import { make_rooftop_player } from "../../assets/components/characters/rooftop_player.mms"
import { sunrise_sky } from "../../assets/components/backgrounds/mountain_sunrise.mms"
import { fountain_pond, fountain_dawn_look } from "../../assets/components/dreams_of_fountains_world.mms"
import { ocean_material } from "../../assets/components/materials/ocean.mms"
import { fall_respawn } from "../../assets/components/fall_respawn.mms"
import { ui_unlit_material } from "../../assets/components/materials/ui_unlit.mms"

let sun = [0.686, 0.242, -0.686]
let horizon = [0.98, 0.70, 0.58]
let zenith = [0.56, 0.40, 0.26]
BGC.rgba(0.95, 0.72, 0.50, 1.0)
AL.rgb(0.28, 0.27, 0.38)
sunrise_sky(sun, { with_sun_disc = false zenith_color = zenith upper_color = [0.98, 0.70, 0.40]
    horizon_color = horizon sun_horizon_color = [1.0, 0.52, 0.22] glow_color = [1.0, 0.78, 0.40]
    cloud_color = [0.98, 0.78, 0.58] below_color = [0.80, 0.58, 0.42] })
T.position(sun[0] * 10.0, sun[1] * 10.0, sun[2] * 10.0) { DL.intensity(1.35).color(1.0, 0.70, 0.42) }
T.position(-sun[0] * 10.0, 6.0, -sun[2] * 10.0) { DL.intensity(0.25).color(0.55, 0.66, 1.0) }

let look = fountain_dawn_look(sun)
let waves = ocean_material({ sun_direction = sun sun_color = [1.0, 0.79, 0.50]
    horizon_color = horizon zenith_color = zenith water_color = look.water_color
    big_height = 0.024 big_length = 5.2 small_height = 0.006 small_length = 1.4 })
let pond = fountain_pond(look, null, waves.material)
pond.root
waves.set_active(true)

let calibration = XrSettings.floor.default_file()
XrSettings.floor.set_correction_meters(XrSettings.floor.correction_meters({ file = calibration }))
let local = make_rooftop_player({ prefix = "local" local_player = true avatar = "mitten"
    use_xr = true use_desktop = false camera_far = 120.0 pointer_material = ui_unlit_material() })
local.label.set_text("You")
local.root.update_transform([4.5, 0.0, 0.0])
local.locomotion
fall_respawn("fountain_droid_fall_respawn", { min_x = 3.0 max_x = 6.0 min_z = -1.0 max_z = 1.0 }, 0.0, 25.0)

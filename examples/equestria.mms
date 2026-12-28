// Ponyville's cobbled square, with all eight pony exports around its fountain.
// Uses the local GLBs in assets/models/local/third_party/pony_sfm/.
//   cargo run --release -- load examples/equestria.mms
//   MITTENS_VIEW=desktop cargo run --release -- load examples/equestria.mms
// Desktop: WASD and mouse look, V toggles camera, right click grabs,
// left click or Space uses the held weapon. XR: sticks move, Y toggles
// camera, grips grab and triggers fire. The crates are in Town Supplies.

import { f32, vec3 } from "types"
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { require_leg_rockets_for_flight } from "../assets/components/characters/rocket_flight_equipment.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"
import { anime_surface, anime_surface_definition } from "../assets/components/materials/anime_surface.mms"
import { cartoon_grass } from "../assets/components/materials/cartoon_grass.mms"
import { ground_surface, surface_box } from "../assets/components/materials/ground_surfaces.mms"
import { sky_cloud_banks } from "../assets/components/backgrounds/clouds.mms"
import { equestria_house, equestria_supply_hut } from "../assets/components/towns/equestria_buildings.mms"

let requested_view = Env.get("MITTENS_VIEW")
let use_desktop = requested_view == "desktop" || requested_view == "flat"
let use_xr = !use_desktop

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
Clock.bpm(120.0)
BGC.rgba(0.50, 0.66, 0.91, 1.0)

let SUN = [0.18, 0.47, -0.86]
let sky_definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/pastel-sky.frag")
    .inputs({
        zenith_color: vec3, zenith_power: f32, horizon_color: vec3, haze_width: f32,
        ground_color: vec3, sun_radius: f32, sun_direction: vec3, sun_strength: f32,
        glow_color: vec3, glow_strength: f32, sun_color: vec3, glow_width: f32,
        time_seconds: f32, tint_strength: f32, sheen_strength: f32, tint_reach: f32
    })
let sky = Material(sky_definition).inputs({
    zenith_color = [0.30, 0.54, 0.89], zenith_power = 1.3,
    horizon_color = [0.79, 0.88, 0.98], haze_width = 0.08,
    ground_color = [0.38, 0.58, 0.36], sun_radius = 0.041,
    sun_direction = SUN, sun_strength = 1.25,
    glow_color = [1.0, 0.96, 0.86], glow_strength = 0.55,
    sun_color = [1.0, 0.99, 0.96], glow_width = 1.0,
    time_seconds = 0.0, tint_strength = 0.05, sheen_strength = 0.08, tint_reach = 0.6
})
let cloud_material = Material(anime_surface_definition("far")).inputs({
    shade_color = [0.59, 0.75, 0.98], shade_strength = 0.67,
    shade_threshold = 0.10, lit_threshold = 1.2,
    rim_color = [0.89, 0.96, 1.0], rim_strength = 0.25, rim_power = 3.0
})
T {
    name = "equestria_sky"
    Raycastable.disabled()
    Selectable.off()
    BG {
        T.scale(160.0, 160.0, 160.0) { R.sphere() { sky } }
    }
    BG.occlusion_and_lighting() {
        sky_cloud_banks([
            [-36.0, 18.0, -66.0, 4.2, 0.15, 5],
            [39.0, 25.0, -69.0, 4.7, -0.25, 5],
        ], [0.81, 0.91, 1.0], cloud_material).root
    }
}
AL.rgb(0.51, 0.51, 0.56)
T.position(SUN[0], SUN[1], SUN[2]) { DL.color(1.0, 0.98, 0.92).intensity(1.6) }
T.position(-0.5, 0.4, 0.6) { DL.color(0.70, 0.79, 1.0).intensity(0.55) }

let grass = cartoon_grass("far", {
    albedo = [0.36, 0.78, 0.22], shade_color = [0.38, 0.54, 0.40],
    lit_threshold = 1.2, fade_near = 12.0, fade_far = 20.0
})
T.position(0.0, -0.5, 0.0).scale(300.0, 1.0, 300.0) {
    name = "equestria_meadow"
    R.cube() {
        grass
        Texture.with_uri("assets/textures/grass/cartoon-grass-tufts.png")
        TextureFiltering.linear()
    }
    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
}
// Separate spans meet at the plaza edges. World-space UVs carry the same
// stone pattern through the joins.
let cobbles = ground_surface("cobblestone", "middle")
let stone = [0.86, 0.78, 0.79]
T {
    name = "equestria_plaza_and_road"
    surface_box([0.0, -0.032, 0.0], [19.0, 0.10, 18.0], stone, cobbles, false)
    for side in [-1.0, 1.0] {
        surface_box([0.0, -0.032, side * 44.5], [5.6, 0.10, 71.0], stone, cobbles, false)
    }
}

let fountain_surface = anime_surface()
T.position(0.0, 0.018, 0.0) {
    name = "equestria_plaza_fountain"
    R.cylinder(1.85, 0.18, 40) { fountain_surface C.rgba(0.86, 0.65, 0.68, 1.0) }
    T.position(0.0, 0.18, 0.0) {
        R.cylinder(1.68, 0.30, 40) { fountain_surface C.rgba(1.0, 0.86, 0.76, 1.0) }
    }
    T.position(0.0, 0.479, 0.0) {
        R.cylinder(1.51, 0.01, 40) { fountain_surface C.rgba(0.27, 0.69, 0.78, 1.0) }
        R.cylinder(0.26, 0.88, 24) { fountain_surface C.rgba(0.89, 0.71, 0.72, 1.0) }
    }
    T.position(0.0, 1.34, 0.0) {
        R.cylinder(0.60, 0.15, 32) { fountain_surface C.rgba(1.0, 0.86, 0.76, 1.0) }
    }
    T.position(0.0, 1.47, 0.0).scale(0.37, 0.48, 0.37) {
        R.sphere() { fountain_surface C.rgba(0.45, 0.82, 0.86, 1.0) }
    }
    T.position(0.0, 0.245, 0.0) {
        Zone.cube([1.65, 0.245, 0.75]) { Collidable.static().friction(0.85) {} }
        Zone.cube([0.75, 0.245, 1.65]) { Collidable.static().friction(0.85) {} }
        Zone.cube([1.27, 0.245, 1.27]) { Collidable.static().friction(0.85) {} }
    }
}

// Each pony export faces +Z in its bind pose. Turn them toward the fountain
// and leave the road through the middle clear on both ends of the square.
let ponies = [
    { model = "revamped_fluttershy_dash" x = -5.7 z = 5.8 },
    { model = "revamped_rainbowdash_shy" x = 5.7 z = 5.8 },
    { model = "revamped_fluttershy_dash_alt" x = 7.1 z = 1.9 },
    { model = "revamped_rainbowdash_shy_alt" x = -7.1 z = 1.9 },
    { model = "revamped_fluttershy_dash_cow" x = -7.1 z = -1.9 },
    { model = "revamped_rainbowdash_shy_cow" x = 7.1 z = -1.9 },
    { model = "revamped_fluttershy_dash_cow_alt" x = 5.7 z = -5.8 },
    { model = "revamped_rainbowdash_shy_cow_alt" x = -5.7 z = -5.8 },
]
for pony in ponies {
    T.position(pony.x, 0.019, pony.z).rotation(0.0, Math.atan2(-pony.x, -pony.z), 0.0) {
        name = pony.model
        Raycastable.disabled()
        Selectable.off()
        GLTF("assets/models/local/third_party/pony_sfm/" + pony.model + ".glb") {}
    }
}

let pink = [1.0, 0.52, 0.67]
let blush = [1.0, 0.66, 0.76]
let rose = [0.93, 0.47, 0.66]
let plum_roof = [0.55, 0.25, 0.48]
let berry_roof = [0.71, 0.30, 0.43]
equestria_house("equestria_west_house", [-12.6, 0.0, -3.8], Math.pi / 2.0, 5.25, pink, plum_roof)
equestria_house("equestria_west_cottage", [-12.1, 0.0, 3.2], Math.pi / 2.0 + 0.12, 4.75, blush, berry_roof)
equestria_house("equestria_east_house", [12.3, 0.0, -3.7], -Math.pi / 2.0, 5.55, rose, berry_roof)
equestria_house("equestria_east_cottage", [12.4, 0.0, 3.5], -Math.pi / 2.0 - 0.13, 4.85, pink, plum_roof)
equestria_house("equestria_north_cottage", [7.1, 0.0, -12.8], -0.23, 5.2, blush, plum_roof)
equestria_supply_hut([-7.5, 0.0, -12.7], 0.18, SUN)

let spawn = [0.0, 0.02, 10.5]
let microphone = AudioInput {}
let voice = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 420.0 voice_level = voice mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
    opaque_bucket = "near"
})
local.root.update_transform(spawn)
if use_desktop {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
        local.locomotion
    }
    PointerLock() { name = "equestria_pointer_lock" }
    XR.off()
} else {
    local.locomotion
    XR.on()
}
let xr_gamepad = query("#local_xr_locomotion")
if xr_gamepad { require_leg_rockets_for_flight(local.root, xr_gamepad) }
fall_respawn("equestria_fall_respawn", { min_x = -2.0 max_x = 2.0 min_z = 9.0 max_z = 12.0 }, 0.0, 6.0)

let panels = player_dock({
    prefix = "equestria" at = spawn local = local use_xr = use_xr use_desktop = use_desktop
    choices = [
        { id = "mitten" label = "Mitten" }, { id = "miku" label = "Miku" },
        { id = "succubus" label = "Succubus" }, { id = "flandre" label = "Flandre" },
    ]
})
panels.root

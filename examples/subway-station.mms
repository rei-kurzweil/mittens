// View flags: XR by default. Set use_desktop = true (and use_xr = false)
// for a desktop window.
let use_xr = true
let use_desktop = false

// Subway Station: a subway train goes round a loop shaped like a running
// track, its south half in the open on a grass terrace and its north half in
// a tunnel under a grassy mountain. You start on the lower station's
// platform, beside the loop's north straight; the train stops there (12 s),
// and you can walk into a car through its open doorways and ride it round
// (step out at the platform). Behind the platform a stairwell (two flights
// and a landing) climbs to the upper station, deeper in the mountain, whose
// straight line crosses above the loop and dead-ends in its tunnel both
// ways; a car stands at its platform. From the upper platform a corridor
// leads to the security room, whose monitors show snapshots from ceiling
// cameras round the stations (Capture on a monitor's keyboard; Camera picks
// which) and whose scope lets you look through one live (head to the
// eyepiece; pull back or grip to leave). In each portal, soft glow splats
// stand for the bright outside seen from the tunnel, fading as you come out.
// Outside: a blue sky with a pastel gold sun (in the sky shader), lit clouds, a
// hill to the west on the plain below the terrace, and blossom trees.
//
//   cargo run --release -- load examples/subway-station.mms
//
// The map: assets/components/towns/subway_loop_layout.mms (plan),
// subway_loop_terrain.mms and subway_loop_stations.mms; the train:
// assets/components/trains/subway_loop_train.mms and subway_car.mms.
// Solo only: the train is not networked.
//
// Desktop: WASD + right-drag, V toggles the camera view. XR: sticks move,
// Y toggles the camera view.

import { f32, vec3 } from "types"
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { anime_surface_definition } from "../assets/components/materials/anime_surface.mms"
import { gaussian_glow_material, glow_point } from "../assets/components/materials/glow_splat.mms"
import { sky_cloud_banks } from "../assets/components/backgrounds/clouds.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"
import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
import { subway_loop_terrain } from "../assets/components/towns/subway_loop_terrain.mms"
import { subway_loop_stations } from "../assets/components/towns/subway_loop_stations.mms"
import { subway_loop_train } from "../assets/components/trains/subway_loop_train.mms"
import { subway_portal_view } from "../assets/components/towns/subway_portal_view.mms"
import { subway_loop_security } from "../assets/components/towns/subway_loop_security.mms"

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
Clock.bpm(120.0)
BGC.rgba(0.36, 0.58, 0.88, 1.0)

// The sun, about 35 degrees up in the south-east, ahead of the portals.
let SUN = [0.36, 0.57, 0.74]

// Sky (Bliss's shader): blue, deepest overhead, with a pale, pastel gold
// sun and its glow. All colours are linear.
let sky_definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/bliss-sky.frag")
    .inputs({
        zenith_color: vec3, zenith_power: f32, horizon_color: vec3, haze_width: f32,
        ground_color: vec3, sun_radius: f32, sun_direction: vec3, sun_strength: f32,
        glow_color: vec3, glow_strength: f32, sun_color: vec3, glow_width: f32
    })
let sky = Material(sky_definition).inputs({
    zenith_color = [0.05, 0.22, 0.66], zenith_power = 1.5,
    horizon_color = [0.55, 0.74, 0.94], haze_width = 0.08,
    ground_color = [0.30, 0.46, 0.30], sun_radius = 0.03,
    sun_direction = SUN, sun_strength = 1.15,
    glow_color = [1.0, 0.93, 0.84], glow_strength = 0.5,
    sun_color = [1.0, 0.97, 0.88], glow_width = 1.0
})
// Clouds: solid, white with a slightly blue shade on the side away from the sun.
let cloud_material = Material(anime_surface_definition("far")).inputs({
    shade_color = [0.72, 0.80, 0.98]
    shade_strength = 0.55
    shade_threshold = 0.1
    lit_threshold = 1.2
    rim_color = [1.0, 1.0, 1.0]
    rim_strength = 0.25
    rim_power = 3.0
})
Raycastable.disabled() {
    Selectable.off()
    BG {
        name = "subway_sky"
        T.scale(160.0, 160.0, 160.0) { R.sphere() { name = "subway_sky_surface" sky } }
    }
    BG.occlusion_and_lighting() {
        name = "subway_clouds"
        sky_cloud_banks([
            [-50.0, 26.0, 70.0, 4.4, 0.40, 5],
            [42.0, 30.0, 86.0, 4.0, -0.30, 5],
            [90.0, 24.0, 10.0, 3.6, 1.10, 3],
            [-70.0, 28.0, -40.0, 4.2, -0.90, 5],
            [10.0, 32.0, -95.0, 3.8, 0.70, 3],
        ], [0.96, 0.97, 1.0], cloud_material).root
    }
}

// Low ambient keeps the tunnels dark away from their lights.
AL.rgb(0.30, 0.34, 0.42)
T.position(SUN[0], SUN[1], SUN[2]) { DL.color(1.0, 0.96, 0.90).intensity(1.6) }
T.position(-0.5, 0.4, -0.6) { DL.color(0.62, 0.74, 1.0).intensity(0.35) }

let layout = subway_loop_layout()
let terrain = subway_loop_terrain(layout)
terrain.root
let stations = subway_loop_stations(layout, terrain.dark)
stations.root

// The train starts at the platform.
let train = subway_loop_train({ name = "subway_train" layout = layout })
train.root

// The outside, seen from the tunnel: soft glow splats filling each portal,
// all one material whose intensity follows how far into the tunnel you are.
// Their colours come from a bake of the actual view out of each portal
// (subway_portal_view.mms, written by bake_subway_portal_views in
// src/engine/graphics/vulkano_subway_portal_bake.rs); until it's baked, they
// are scattered sky, grass, blossom and sunlit colours.
let PORTAL_SPLATS = 110
let PORTAL_GLOW = 1.2
let PORTAL_ALPHA = 0.35
fn hash01(seed) {
    let x = Math.sin(seed * 12.9898 + 78.233) * 43758.5453
    return x - Math.floor(x)
}
fn portal_splat_color(seed, height) {
    let pick = hash01(seed + 5.0)
    if pick < 0.12 { return [1.0, 0.72, 0.82, 0.3] }
    if height > 0.42 {
        if pick < 0.2 { return [1.0, 0.86, 0.52, 0.3] }
        let pale = hash01(seed + 7.0)
        return [0.55 + 0.4 * pale, 0.75 + 0.22 * pale, 1.0, 0.3]
    }
    let shade = hash01(seed + 9.0)
    return [0.36 + 0.14 * shade, 0.80 + 0.12 * shade, 0.30, 0.3]
}
let portal_glow = gaussian_glow_material(PORTAL_GLOW)
let tunnel = layout.tunnel
// Each half circle leaves the cliff here, heading straight out.
let portal_x = layout.straight_half + layout.curve_radius
let portal_view = subway_portal_view()
let portal_children = []
if portal_view.baked {
    for view in [portal_view.east, portal_view.west] {
        for splat in view {
            // Bind with let: a component written inline as an argument stays unbuilt.
            let one = T.position(splat[0], splat[1], splat[2]) {
                glow_point(splat[3], [splat[4], splat[5], splat[6], PORTAL_ALPHA])
            }
            portal_children.push(one)
        }
    }
} else {
    for side in [-1.0, 1.0] {
        for i in range(PORTAL_SPLATS) {
            let seed = i * 3.1 + side * 977.0
            let height = hash01(seed + 1.0)
            let x = side * portal_x + (hash01(seed + 2.0) - 0.5) * (2.0 * tunnel.half_width - 1.4)
            let y = 0.6 + height * (tunnel.height - 1.2)
            let z = -1.4 - hash01(seed + 3.0) * 2.0
            let one = T.position(x, y, z) {
                glow_point(0.9 + 1.2 * hash01(seed + 4.0), portal_splat_color(seed, height))
            }
            portal_children.push(one)
        }
    }
}
let portal_splats = T {
    name = "subway_portal_splats"
    Raycastable.disabled()
    portal_glow
    for child in portal_children { child }
}
portal_splats

// The player: XR or desktop by the flags above, with voice driving the
// avatar's mouth, eye tracking when available, and the avatar's spring bones.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 420.0 voice_level = voice_level mouth_tuning = mouth_tuning opaque_bucket = "near"
})
local.label.set_text("You")
// On the lower platform, west of the stairwell's door.
local.root.update_transform([-10.0, layout.platform.top, layout.platform.edge_z - 4.0])
if use_desktop && !use_xr {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() }
        local.root
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
if use_xr {
    XrSettings.floor.set_correction_meters(XrSettings.floor.correction_meters({ file = XrSettings.floor.default_file() }))
}
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
}
if use_xr {
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })
}
fall_respawn("subway_fall_respawn", { min_x = -60.0 max_x = 60.0 min_z = 0.0 max_z = 60.0 }, layout.plain_y, 6.0)

// The security wing off the upper station: a corridor, a stairwell back
// down, the security room (monitors showing captures from ceiling cameras
// round the stations, and a viewing scope), and a washroom built when you
// first come near it.
let security = subway_loop_security(layout, terrain.dark, local, {})
security.root
on_global("FrameTick", fn(event) { security.tick(event.dt_sec) })

// From outside, a dark film just inside each portal keeps the tunnel looking
// dark: one transparent black sheet per portal, easing out over the last
// FILM_FADE metres as you walk up to it, and taken out of the scene while you're in
// the tunnel (built again when you come back out).
let FILM_ALPHA = 0.8
let FILM_FADE = 20.0
let film_holder = T { name = "subway_portal_film_holder" Raycastable.disabled() }
film_holder
let films = { root = null sheets = [] alpha = -1.0 }
fn build_films() {
    let root = T {
        name = "subway_portal_films"
        for side in [-1.0, 1.0] {
            T.position(side * portal_x, tunnel.height / 2.0, -1.3).scale(2.0 * tunnel.half_width, tunnel.height, 0.02) {
                R.cube() { C.rgba(0.0, 0.0, 0.0, FILM_ALPHA) }
            }
        }
    }
    film_holder.attach(root)
    films.root = root
    films.sheets = root.query_all("renderable")
    films.alpha = -1.0
}
build_films()

// Ten times a second, from where you are:
//   the portal glow: full from 7 m inside the cliff, none outside it (or
//   above the lower tunnel), the splats hidden while it's none;
//   the films: gone while you're inside, otherwise easing out within
//   FILM_FADE metres of the nearer portal.
let portal_fade = { elapsed = 0.0 level = -1.0 }
on_global("FrameTick", fn(event) {
    portal_fade.elapsed = portal_fade.elapsed + event.dt_sec
    if portal_fade.elapsed < 0.1 { return }
    portal_fade.elapsed = 0.0
    let p = local.root.world_trs().translation

    let inside = p[2] < -0.5 && p[1] < layout.mountain.top
    if inside && films.root {
        films.root.remove_subtree()
        films.root = null
    }
    if !inside {
        if !films.root { build_films() }
        let nearest = 1000.0
        for side in [-1.0, 1.0] {
            let dx = p[0] - side * portal_x
            let d = Math.sqrt(dx * dx + p[2] * p[2])
            if d < nearest { nearest = d }
        }
        // Easing in from 2 m to FILM_FADE metres away.
        let t = Math.clamp((nearest - 2.0) / (FILM_FADE - 2.0), 0.0, 1.0)
        let alpha = FILM_ALPHA * t * t * (3.0 - 2.0 * t)
        alpha = Math.floor(alpha * 20.0 + 0.5) / 20.0
        if alpha != films.alpha {
            films.alpha = alpha
            for sheet in films.sheets { sheet.set_color([0.0, 0.0, 0.0, alpha]) }
        }
    }

    let level = Math.clamp((-p[2] - 1.0) / 6.0, 0.0, 1.0)
    if p[1] > tunnel.height { level = 0.0 }
    level = Math.floor(level * 20.0 + 0.5) / 20.0
    if level == portal_fade.level { return }
    let shown = level > 0.0
    if shown != (portal_fade.level > 0.0) || portal_fade.level < 0.0 {
        let s = 0.0
        if shown { s = 1.0 }
        portal_splats.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [s, s, s])
    }
    portal_fade.level = level
    portal_glow.set_input("intensity", PORTAL_GLOW * level)
})

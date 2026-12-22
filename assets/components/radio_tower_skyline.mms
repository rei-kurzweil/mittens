import { gaussian_clouds } from "./backgrounds/gaussian_clouds.mms"
import { anime_surface_definition } from "./materials/anime_surface.mms"
import { gaussian_glow_material } from "./materials/glow_splat.mms"
import { truss_geometry, truss_span, truss_box, TRUSS_BOX_COLOR, TRUSS_WIDTH } from "./truss.mms"

// A red beacon at `at`: its halo (under glow, a gaussian_glow_material
// shared by an ancestor) and point light flash on together at beat `phase`
// (0 to 6) of a 12-beat loop and again 6 beats later, then fade.
export fn radio_tower_beacon(id: str, at: vec3, glow: any, phase: f32) -> any {
    let color = C.rgba(1.0, 0.025, 0.008, 0.0) {
        name = "radio_tower_beacon_color_" + id
    }
    let light = PL.color(1.0, 0.018, 0.008).intensity(0.0).distance(8.0) {
        name = "radio_tower_beacon_light_" + id
    }
    let fade = T {
        Transition { duration_beats(2.6) ease_out_quad() replace_same_target() }
    }
    let state = { target = 0.0 brightness = 0.0 }

    fn set_brightness(value: f32) {
        if value == state.brightness { return }
        state.brightness = value
        color.set_color([1.0, 0.025, 0.008, value])
        light.set_intensity(5.0 * value)
    }
    fn flash(target: f32) {
        // Alternate between endpoints so each keyframe starts at full brightness.
        state.target = target
        set_brightness(1.0)
        fade.update_transform([target, 0.0, 0.0])
    }
    let pulse = Animation.looping().length(12.0) {
        // The scheduler measures keyframes from the first beat in the clip.
        Keyframe.at(0.0) {}
        Keyframe.at(phase) { flash(1.0) }
        Keyframe.at(phase + 6.0) { flash(0.0) }
    }
    let root = T.position(at[0], at[1], at[2]) {
        name = "radio_tower_beacon_" + id
        light
        T.scale(0.0001, 0.0001, 0.65) { R.octagon() { glow color } }
        fade
        pulse
    }
    on_global("FrameTick", fn(event) {
        set_brightness(Math.abs(state.target - fade.trs().translation[0]))
    })
    return root
}

// The towers turn to boxes from here: they stand far enough off that at
// the trestle's 60 m they were boxes from everywhere you play.
let SKYLINE_BOX_DISTANCE = 150.0
let STEEL_COLOR = [0.62, 0.66, 0.78]

fn skyline_batch(material: any, color: vec3, bars: any, label: str) -> any {
    return CombineMesh {
        name = label
        material
        C.rgba(color[0], color[1], color[2], 1.0)
        bars
    }
}

// The near truss, climbable: its bars kept beside the batch for the hands'
// grip rays (as buildings/radio_tower.mms does).
fn climbable_batch(material: any, color: vec3, bars: any, label: str) -> any {
    return T {
        Climbable {}
        Raycastable.enabled()
        CombineMesh.keep_transforms() {
            name = label
            material
            C.rgba(color[0], color[1], color[2], 1.0)
            bars
        }
    }
}

// A solid box (centre, size) to stand on or climb against; drawn by others.
fn solid(center: vec3, size: vec3) -> any {
    return T.position(center[0], center[1], center[2]).scale(size[0], size[1], size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// shift_x and shift_z move the whole skyline (towers, gantry, blocks,
// clouds) along x and z. The towers and the gantry are climbable and solid,
// and the concrete blocks on the gantry are solid to stand on.
export fn radio_tower_skyline(light_direction: vec3, cloud_options: any, shift_x: any, shift_z: any) -> any {
    let base = -1.0
    let dx = 0.0
    if shift_x { dx = shift_x }
    let dz = 0.0
    if shift_z { dz = shift_z }
    let towers = [
        { id = "near" x = -15.0 + dx z = -45.0 + dz bays = 23 },
        { id = "far" x = -26.0 + dx z = -52.0 + dz bays = 25 },
    ]
    let gantry = [-20.0 + dx, 9.0, -58.0 + dz]
    let banks = []
    for tower in towers {
        tower.top = base + truss_span(tower.bays)
        banks.push([tower.x + 1.8, tower.top + 0.5, tower.z + 1.0, 16.0])
    }
    let glow = gaussian_glow_material(3.2)
    // Moonlit steel and concrete with a bright rim, so the distant towers
    // read against the night sky.
    let steel = Material(anime_surface_definition("far")).inputs({
        shade_color = [0.36, 0.40, 0.55] shade_strength = 0.5 shade_threshold = 0.1 lit_threshold = 1.2
        rim_color = [0.85, 0.88, 1.0] rim_strength = 0.45 rim_power = 2.5
    })
    if cloud_options == null {
        cloud_options = {
            light_direction = light_direction light_color = [0.24, 0.29, 0.43] ambient_color = [0.13, 0.15, 0.23]
            ambient = 0.72 opacity = 0.77 splats_per_bank = 54.0 splat_size = 1.18
            falloff = 3.2 directional_gain = 0.12 point_gain = 0.80 seed = 32.0
        }
    }
    return T {
        name = "radio_tower_skyline"
        Raycastable.disabled()
        glow
        // Each tower (and the gantry between) switches on its own: whole
        // truss near, a tall light grey box from SKYLINE_BOX_DISTANCE; the
        // beacons stay either way.
        for tower in towers {
            let height = tower.top - base
            T.position(tower.x, (base + tower.top) / 2.0, tower.z).rotation(0.0, 0.0, Math.pi / 2.0) {
                LOD.radius(height / 2.0) {
                    climbable_batch(steel, STEEL_COLOR, truss_geometry(tower.bays), "radio_tower_skyline_steel_" + tower.id)
                    LOD.level(SKYLINE_BOX_DISTANCE) { skyline_batch(steel, TRUSS_BOX_COLOR, truss_box(truss_span(tower.bays)), "radio_tower_skyline_box_" + tower.id) }
                }
            }
            solid([tower.x, (base + tower.top) / 2.0, tower.z], [TRUSS_WIDTH, height, TRUSS_WIDTH])
        }
        T.position(gantry[0], gantry[1], gantry[2]) {
            LOD.radius(truss_span(32) / 2.0) {
                climbable_batch(steel, STEEL_COLOR, truss_geometry(32), "radio_tower_skyline_steel_gantry")
                LOD.level(SKYLINE_BOX_DISTANCE) { skyline_batch(steel, TRUSS_BOX_COLOR, truss_box(truss_span(32)), "radio_tower_skyline_box_gantry") }
            }
        }
        solid(gantry, [truss_span(32), TRUSS_WIDTH, TRUSS_WIDTH])
        CombineMesh {
            name = "radio_tower_skyline_concrete"
            steel
            C.rgba(0.58, 0.59, 0.66, 1.0)
            for x in [-34.0, -20.0, -6.0] {
                T.position(x + dx, 10.2, -58.0 + dz).scale(6.0, 1.0, 10.0) { R.cube() {} }
            }
        }
        for x in [-34.0, -20.0, -6.0] { solid([x + dx, 10.2, -58.0 + dz], [6.0, 1.0, 10.0]) }
        for i in range(len(towers)) {
            let tower = towers[i]
            radio_tower_beacon(tower.id, [tower.x, tower.top - 1.7, tower.z + 0.85], glow, i * 3.0)
        }
        gaussian_clouds(banks, cloud_options)
    }
}

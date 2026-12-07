// Feedback for using a shield power-up: a 2 s burst of gaussian glows
// around the player. Arcs of glow (annular segments) orbit the body at
// different heights, speeds and directions, fading in and out, while one
// large glow at the centre swells and fades. Blue for the blue power-up;
// yellow and light red arcs, round a yellow glow, for the yellow one.
//
// shield_recharge(kind) returns the effect's root: attach it to the
// player's shield mount (chest height; the arcs reach from the hips to the
// head). It removes itself when it ends. Every splat shares one gaussian
// material held by keep_shared, so removing an effect leaves it in place.
import { gaussian_glow_material, glow_line, glow_point, keep_shared } from "./materials/glow_splat.mms"

let SECONDS = 2.0
let BEATS_PER_SECOND = 2.0
// Keyframes this often; each Transition eases linearly to the next pose.
let STEP = 0.25
let STEPS = 8
let BLUE = [0.30, 0.62, 1.0]
let YELLOW = [1.0, 0.86, 0.30]
let LIGHT_RED = [1.0, 0.55, 0.50]
// Per arc: height from the mount (m), orbit radius, turn rate (rad/s,
// negative turns the other way; at most about 6, so a step stays well under
// half a turn), its start angle and the arc's span (radians).
let ARCS = [
    { height = -0.62 radius = 0.50 speed = 3.2 start = 0.0 span = 1.3 },
    { height = -0.28 radius = 0.58 speed = -4.6 start = 2.1 span = 1.0 },
    { height = 0.06 radius = 0.54 speed = 5.4 start = 4.2 span = 1.5 },
    { height = 0.38 radius = 0.46 speed = -2.8 start = 1.0 span = 1.1 },
    { height = 0.66 radius = 0.36 speed = 4.0 start = 3.3 span = 0.9 },
]
let PIECES = 6
// The arcs' brightness at each keyframe: in fast, out over the last half.
let ARC_ALPHA = [0.0, 0.9, 1.0, 1.0, 0.85, 0.6, 0.35, 0.15, 0.0]
let GLOW_ALPHA = [0.9, 0.75, 0.6, 0.48, 0.36, 0.25, 0.15, 0.07, 0.0]
let GLOW_RADIUS = 1.1

let shared = { material = null }
fn material() {
    if !shared.material { shared.material = keep_shared(gaussian_glow_material(2.2)) }
    return shared.material
}

// An arc of `span` radians at `radius` in the XZ plane, centred on local +X:
// short glow lines laid along it, each tangent to the circle.
fn arc(radius, span, color) {
    let length = radius * span / PIECES * 1.2
    return T {
        for i in range(PIECES) {
            let angle = -span / 2.0 + span * (i + 0.5) / PIECES
            T.rotation(0.0, angle, 0.0) {
                T.position(radius, 0.0, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) {
                    glow_line(length, 0.035, [color[0], color[1], color[2], 0.0])
                }
            }
        }
    }
}

// kind: "blue" or "yellow".
export fn shield_recharge(kind) {
    let colors = [BLUE]
    let core = BLUE
    if kind == "yellow" {
        colors = [YELLOW, LIGHT_RED]
        core = YELLOW
    }
    let orbits = []
    let glow = T.scale(0.15, 0.15, 0.15) {
        Transition { duration_beats(SECONDS * BEATS_PER_SECOND) ease_out_quad() replace_same_target() }
        glow_point(GLOW_RADIUS, [core[0], core[1], core[2], GLOW_ALPHA[0]])
    }
    let root = T {
        name = "shield_recharge"
        Raycastable.disabled()
        Selectable.off()
        material()
        for index in range(len(ARCS)) {
            let spec = ARCS[index]
            let color = colors[index % len(colors)]
            let orbit = T.position(0.0, spec.height, 0.0).rotation(0.0, spec.start, 0.0) {
                Transition { duration_beats(STEP * BEATS_PER_SECOND) linear() replace_same_target() }
                arc(spec.radius, spec.span, color)
            }
            orbit
            orbits.push({ spec = spec color = color orbit = orbit parts = orbit.query_all("renderable") })
        }
        glow
    }
    let glow_parts = glow.query_all("renderable")
    fn at(step) {
        let time = step * STEP
        for entry in orbits {
            let spec = entry.spec
            entry.orbit.update_transform([0.0, spec.height, 0.0], [0.0, spec.start + spec.speed * time, 0.0], [1.0, 1.0, 1.0])
            for part in entry.parts {
                part.set_color([entry.color[0], entry.color[1], entry.color[2], ARC_ALPHA[step]])
            }
        }
        for part in glow_parts { part.set_color([core[0], core[1], core[2], GLOW_ALPHA[step]]) }
    }
    // One keyframe per step, through a function so each keeps its own step.
    fn key(step) {
        return Keyframe.at(step * STEP * BEATS_PER_SECOND) { at(step) }
    }
    let animation = Animation.paused().length(SECONDS * BEATS_PER_SECOND) {
        name = "shield_recharge_clip"
        Keyframe.at(0.0) {
            at(0)
            // Swells over the whole effect (its Transition eases there).
            glow.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        }
        // Steps 1 to 7; the last step's place is the end, which removes it.
        for step in range(STEPS - 1) { key(step + 1) }
        Keyframe.at(SECONDS * BEATS_PER_SECOND) { root.remove_subtree() }
    }
    root.attach(animation)
    animation.play()
    return root
}

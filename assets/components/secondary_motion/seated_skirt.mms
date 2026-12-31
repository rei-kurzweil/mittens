import { f32, str, vec3, vec4 } from "types"
import { rotate } from "../characters/npc_mitten/util.mms"

// A sitting pose for a skirt of spring bone panels: the front lies forward
// over the thighs, the sides follow them partway, the back hangs as it was.
//
// Each panel's root joint hangs from a hinge under the pelvis. A panel's
// springs hold it near its rest direction in its parent's frame, so turning
// the hinge moves that direction, and the skirt keeps swaying around the
// sitting shape. Standing, every hinge is at identity and changes nothing.
//
// Angles are from hanging straight down (0) to straight ahead (90).
let FRONT_LIFT = 75.0
let SIDE_LIFT = 55.0

type SeatedSkirtOptions = {
    model: any        // the GLTF, once initialized
    pelvis: str       // selector of the joint the panels hang from
    // Selectors of each panel's root joint and the joint after it.
    panels: any
    left_leg: str     // selectors of the hip joints
    right_leg: str
}

fn minus(a: vec3, b: vec3) -> vec3 { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: vec3, b: vec3) -> f32 { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: vec3, b: vec3) -> vec3 {
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(v: vec3) -> vec3 {
    let length = Math.max(Math.sqrt(dot(v, v)), 0.000001)
    return [v[0] / length, v[1] / length, v[2] / length]
}
fn conjugate(q: vec4) -> vec4 { return [-q[0], -q[1], -q[2], q[3]] }

// Returns { set_seated(frame, seated) }: frame is any transform upright with
// the body, such as the one the model sits in.
export fn seated_skirt(options: SeatedSkirtOptions) -> any {
    let pelvis = options.model.query(options.pelvis)
    let left_leg = options.model.query(options.left_leg)
    let right_leg = options.model.query(options.right_leg)
    let panels = []
    if pelvis && left_leg && right_leg {
        for panel in options.panels {
            let joint = options.model.query(panel[0])
            if joint {
                let hinge = T { name = "seated_skirt_hinge" }
                pelvis.attach(hinge)
                hinge.attach(joint)
                panels.push({ joint = joint next = options.model.query(panel[1]) hinge = hinge })
            }
        }
    }
    let state = { seated = false }

    fn turn(hinge: any, pivot: vec3, axis: vec3, degrees: f32) {
        let half = degrees * Math.pi / 360.0
        let s = Math.sin(half)
        let q = [axis[0] * s, axis[1] * s, axis[2] * s, Math.cos(half)]
        // About the panel's own root, which stays where it is.
        hinge.trs({ translation = minus(pivot, rotate(q, pivot)) rotation_quat_xyzw = q scale = [1.0, 1.0, 1.0] })
    }

    fn sit(frame: any) {
        // The body's axes in the pelvis's own frame, whatever its bones use.
        let into_pelvis = conjugate(pelvis.world_trs().rotation_quat_xyzw)
        let up = unit(rotate(into_pelvis, rotate(frame.world_trs().rotation_quat_xyzw, [0.0, 1.0, 0.0])))
        let across = rotate(into_pelvis, minus(left_leg.world_trs().translation, right_leg.world_trs().translation))
        let ahead = unit(cross(across, up))
        let left = cross(up, ahead)
        let center = [0.0, 0.0, 0.0]
        for panel in panels {
            let at = panel.joint.trs().translation
            for i in range(3) { center[i] = center[i] + at[i] / len(panels) }
        }
        for panel in panels {
            let pivot = panel.joint.trs().translation
            let out = minus(pivot, center)
            let forward = dot(out, ahead)
            let sideways = dot(out, left)
            // 1 at the front, 0 at the sides, -1 at the back.
            let front = forward / Math.max(Math.sqrt(forward * forward + sideways * sideways), 0.000001)
            // How far ahead it already flares.
            let flare = 0.0
            if panel.next {
                let along = rotate(into_pelvis, minus(panel.next.world_trs().translation, panel.joint.world_trs().translation))
                flare = Math.atan2(dot(along, ahead), -dot(along, up)) * 180.0 / Math.pi
            }
            let target = SIDE_LIFT + (FRONT_LIFT - SIDE_LIFT) * Math.max(front, 0.0)
            let share = Math.clamp(1.0 + front, 0.0, 1.0)
            turn(panel.hinge, pivot, left, (flare - target) * share)
        }
    }

    fn set_seated(frame: any, seated: bool) {
        if seated == state.seated { return }
        state.seated = seated
        if seated { sit(frame) return }
        for panel in panels {
            panel.hinge.trs({ translation = [0.0, 0.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
        }
    }
    return { set_seated = set_seated }
}

import { f32, str } from "types"
import { seated_skirt } from "./seated_skirt.mms"

// Everything a skirt of joint panels needs, for any model with a humanoid
// bone map: springs, colliders down the legs, and a sitting pose. A model
// says only which joints its skirt has (a Skirt); the legs come from its bone
// map and the pelvis is whatever the panels hang from. rooftop_player installs
// it for any avatar whose factory returns a `skirt`.

// One panel. joints: selectors from the waist down. A single one takes the
// whole chain below it, and next then names the joint after it.
type SkirtPanel = { joints: any, next?: str, max_swing?: f32 }

type Skirt = {
    panels: any             // SkirtPanels, in any order around the waist
    stiffness: f32
    drag_force: f32
    max_swing?: f32         // degrees per joint, for panels without their own
    end_ratio: f32          // length past the last joint, to the one before
    // Spheres on each leg, [{ at, radius }]: at runs from the hip (0) to the
    // knee (1), radius is in the model's own units. Default LEG_SPHERES.
    leg_spheres?: any
}

// Down the whole thigh, so a skirt of any length meets the ones it reaches;
// radii as shares of the thigh's length.
let LEG_SPHERES = [
    { at = 0.25, share = 0.2 },
    { at = 0.5, share = 0.18 },
    { at = 0.75, share = 0.16 },
    { at = 1.0, share = 0.14 },
]
let HIT_RADIUS = 0.01

fn length(v: any) -> f32 { return Math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) }

fn leg_colliders(model: any, skirt: Skirt, legs: any) -> any {
    let group = SpringColliders { name = "skirt_leg_colliders" }
    model.attach(group)
    let spheres = LEG_SPHERES
    if skirt["leg_spheres"] != null { spheres = skirt.leg_spheres }
    let colliders = []
    for sphere in spheres {
        let points = []
        let radius = 0.0
        for leg in legs {
            let to_knee = leg.knee.trs().translation
            let at = sphere.at
            let point = T.position(to_knee[0] * at, to_knee[1] * at, to_knee[2] * at) { name = "skirt_leg_point" }
            leg.thigh.attach(point)
            points.push(point)
            if sphere["radius"] != null { radius = sphere.radius * model.import_scale() }
            else { radius = sphere.share * length(to_knee) }
        }
        let collider = SpringCollider.spheres(points, radius) { name = "skirt_leg_collider" }
        group.attach(collider)
        colliders.push(collider)
    }
    return colliders
}

fn panel_spring(panel: any, skirt: Skirt, colliders: any) -> any {
    let swing = 180.0
    if skirt["max_swing"] != null { swing = skirt.max_swing }
    if panel["max_swing"] != null { swing = panel.max_swing }
    if len(panel.joints) == 1 {
        return SpringBone.from_root(panel.joints[0])
            .stiffness(skirt.stiffness).drag_force(skirt.drag_force).max_swing(swing)
            .virtual_end_length_ratio(skirt.end_ratio).colliders(colliders).hit_radius(HIT_RADIUS)
    }
    return SpringBone("skirt:" + panel.joints[0]).virtual_end_length_ratio(skirt.end_ratio)
        .colliders(colliders).hit_radius(HIT_RADIUS) {
        for joint in panel.joints {
            SpringJoint(joint).stiffness(skirt.stiffness).drag_force(skirt.drag_force).max_swing(swing)
        }
    }
}

// Call once the model is initialized and any joints are rearranged. Returns
// { set_seated(frame, seated) }; frame is a transform upright with the body.
export fn skirt_rig(model: any, skirt: Skirt) -> any {
    let left = { thigh = model.humanoid_bone("left_upper_leg") knee = model.humanoid_bone("left_lower_leg") }
    let right = { thigh = model.humanoid_bone("right_upper_leg") knee = model.humanoid_bone("right_lower_leg") }
    let colliders = []
    let pose = null
    if left.thigh && left.knee && right.thigh && right.knee {
        colliders = leg_colliders(model, skirt, [left, right])
        let panels = []
        for panel in skirt.panels {
            let next = null
            if len(panel.joints) > 1 { next = model.query(panel.joints[1]) }
            else if panel["next"] != null { next = model.query(panel.next) }
            let joint = model.query(panel.joints[0])
            if joint { panels.push({ joint = joint next = next }) }
            else { print("[skirt] no joint " + panel.joints[0]) }
        }
        pose = seated_skirt({ panels = panels left_leg = left.thigh right_leg = right.thigh })
    } else {
        print("[skirt] the bone map has no legs; springs only")
    }
    // After the hinges and colliders they bind to.
    let springs = SecondaryMotion { name = "skirt_springs" }
    for panel in skirt.panels {
        let spring = panel_spring(panel, skirt, colliders)
        springs.attach(spring)
    }
    model.attach(springs)
    fn set_seated(frame: any, seated: bool) { if pose { pose.set_seated(frame, seated) } }
    return { set_seated = set_seated }
}

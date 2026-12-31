import { install_avatar_equipment, install_wrist_slots } from "./avatar_equipment.mms"
import { seated_skirt } from "../secondary_motion/seated_skirt.mms"

// Setup is in docs/how_to/flandre-avatar.md. Keep the author's terms with the GLB.
let flandre_download = "https://3d.nicovideo.jp/works/td92128"
export let flandre_uri: str = "assets/models/local/third_party/flandre_scarlet/flandre_scarlet.glb"

export fn flandre_missing_notice(choice: str) -> any {
    if choice == "flandre" && !File.asset_exists(flandre_uri) {
        return "Download Flandre to use this avatar.\n" + flandre_download
    }
    return null
}

let eye_height = 1.187
let eye_offset: vec3 = [-0.002, 0.040, 0.083]

fn flandre_bones() -> any {
    return HumanoidBoneMap()
        .slot("hips", "[name='腰']")
        .slot("spine", "[name='上半身']")
        .slot("chest", "[name='上半身2']")
        .slot("upper_chest", "[name='上半身3']")
        .slot("neck", "[name='首']")
        .slot("head", "[name='頭']")
        .slot("left_eye", "[name='左目']")
        .slot("left_shoulder", "[name='左肩']")
        .slot("left_upper_arm", "[name='左腕']")
        .slot("left_lower_arm", "[name='左ひじ']")
        .slot("left_hand", "[name='左手首']")
        .slot("left_upper_leg", "[name='左足']")
        .slot("left_lower_leg", "[name='左ひざ']")
        .slot("left_foot", "[name='左足首']")
        .slot("left_toes", "[name='左足先EX']")
        .slot("left_thumb_metacarpal", "[name='左親指０']")
        .slot("left_thumb_proximal", "[name='左親指１']")
        .slot("left_thumb_distal", "[name='左親指２']")
        .slot("left_index_proximal", "[name='左人指１']")
        .slot("left_index_intermediate", "[name='左人指２']")
        .slot("left_index_distal", "[name='左人指３']")
        .slot("left_middle_proximal", "[name='左中指１']")
        .slot("left_middle_intermediate", "[name='左中指２']")
        .slot("left_middle_distal", "[name='左中指３']")
        .slot("left_ring_proximal", "[name='左薬指１']")
        .slot("left_ring_intermediate", "[name='左薬指２']")
        .slot("left_ring_distal", "[name='左薬指３']")
        .slot("left_little_proximal", "[name='左小指１']")
        .slot("left_little_intermediate", "[name='左小指２']")
        .slot("left_little_distal", "[name='左小指３']")
        .slot("right_eye", "[name='右目']")
        .slot("right_shoulder", "[name='右肩']")
        .slot("right_upper_arm", "[name='右腕']")
        .slot("right_lower_arm", "[name='右ひじ']")
        .slot("right_hand", "[name='右手首']")
        .slot("right_upper_leg", "[name='右足']")
        .slot("right_lower_leg", "[name='右ひざ']")
        .slot("right_foot", "[name='右足首']")
        .slot("right_toes", "[name='右足先EX']")
        .slot("right_thumb_metacarpal", "[name='右親指０']")
        .slot("right_thumb_proximal", "[name='右親指１']")
        .slot("right_thumb_distal", "[name='右親指２']")
        .slot("right_index_proximal", "[name='右人指１']")
        .slot("right_index_intermediate", "[name='右人指２']")
        .slot("right_index_distal", "[name='右人指３']")
        .slot("right_middle_proximal", "[name='右中指１']")
        .slot("right_middle_intermediate", "[name='右中指２']")
        .slot("right_middle_distal", "[name='右中指３']")
        .slot("right_ring_proximal", "[name='右薬指１']")
        .slot("right_ring_intermediate", "[name='右薬指２']")
        .slot("right_ring_distal", "[name='右薬指３']")
        .slot("right_little_proximal", "[name='右小指１']")
        .slot("right_little_intermediate", "[name='右小指２']")
        .slot("right_little_distal", "[name='右小指３']")
}

// Reparent the elbow and wrist out from under their twist controls. The
// inverse-parent bind transforms preserve the skin's world-space bind pose.
fn prepare_arms(model: any) {
    let scale = model.import_scale()
    for link in [
        { parent = "左腕" child = "左ひじ" length = 0.191431 rotation = [0.0221508, 0.0010105, -0.0369720, 0.9990720] },
        { parent = "左ひじ" child = "左手首" length = 0.187401 rotation = [0.0308905, 0.0016591, 0.0283564, 0.9991206] },
        { parent = "右腕" child = "右ひじ" length = 0.191432 rotation = [-0.0221556, -0.0010106, -0.0369724, 0.9990718] },
        { parent = "右ひじ" child = "右手首" length = 0.187400 rotation = [-0.0308881, -0.0016591, 0.0283571, 0.9991207] }
    ] {
        let parent = model.query("[name='" + link.parent + "']")
        let child = model.query("[name='" + link.child + "']")
        if parent && child {
            parent.attach(child)
            child.trs({
                translation = [0.0, link.length * scale, 0.0]
                rotation_quat_xyzw = link.rotation
                scale = [1.0, 1.0, 1.0]
            })
        }
    }
}

let skirt_panels = ["0", "1", "2", "3", "4", "5", "6", "7", "8"]
// Metres at the model's own size (scaled with it). Only the joints between a panel's segments
// and its end are tested, so these are a little wider than the legs.
let THIGH_RADIUS = 0.075
let KNEE_RADIUS = 0.06

// Spheres halfway down each thigh and at each knee, for the skirt to rest on.
// They push it past its max_swing when a leg needs the room.
fn install_leg_colliders(model: any) {
    let thighs = []
    let knees = []
    for side in ["左", "右"] {
        let thigh = model.query("[name='" + side + "足']")
        let knee = model.query("[name='" + side + "ひざ']")
        if thigh && knee {
            let to_knee = knee.trs().translation
            let middle = T.position(to_knee[0] / 2.0, to_knee[1] / 2.0, to_knee[2] / 2.0) { name = "flandre_mid_thigh" }
            thigh.attach(middle)
            thighs.push(middle)
            knees.push(knee)
        }
    }
    if len(thighs) == 0 { return }
    let scale = model.import_scale()
    let colliders = SpringColliders {
        SpringCollider.spheres(thighs, THIGH_RADIUS * scale) { name = "flandre_thigh_colliders" }
        SpringCollider.spheres(knees, KNEE_RADIUS * scale) { name = "flandre_knee_colliders" }
    }
    model.attach(colliders)
}

fn flandre_secondary_motion() -> any {
    return SecondaryMotion {
        // The nine skirt panels each have a straight chain beneath 下半身.
        for panel in skirt_panels {
            SpringBone.from_root("[name='スカート_0_" + panel + "']")
                .stiffness(5.0).drag_force(0.7).max_swing(8).virtual_end_length_ratio(0.4)
                .colliders(["[name='flandre_thigh_colliders']", "[name='flandre_knee_colliders']"]).hit_radius(0.01)
        }
        SpringBone.from_root("[name='サイドテール1']")
            .stiffness(2.4).drag_force(0.55).max_swing(22)
            .gravity(0.65, [0, -1, 0]).virtual_end_length_ratio(0.5)
    }
}

export fn make_flandre(model_name: str, track_hands: bool, bucket: any, target_meters: any, pose: any) -> any {
    let model = GLTF(flandre_uri) {
        name = model_name
        if target_meters != null { target_height(target_meters) }
        if track_hands { HandTracking().source("openxr") }
        flandre_bones()
        // The local export is prepared by tools/models/repair_flandre_glb.py.
        MorphTargetMap()
            .slot("left_eye_blink", "ウィンク２")
            .slot("right_eye_blink", "ｳｨﾝｸ２右")
            .slot("viseme_aa", "あ")
    }
    let skirt = { pose = null }
    on(model, "GLTFInitialized", fn(event) {
        prepare_arms(event.gltf)
        let panels = []
        for panel in skirt_panels {
            panels.push(["[name='スカート_0_" + panel + "']", "[name='スカート_1_" + panel + "']"])
        }
        skirt.pose = seated_skirt({ model = event.gltf pelvis = "[name='下半身']" panels = panels
            left_leg = "[name='左足']" right_leg = "[name='右足']" })
        // After the colliders and hinges it binds to.
        install_leg_colliders(event.gltf)
        let motion = flandre_secondary_motion()
        event.gltf.attach(motion)
    })
    install_avatar_equipment(model, [
        ["左足", [0.139, 0.108, 0.010], 0.15, Math.pi / 2.0],
        ["右足", [-0.139, 0.108, 0.010], 0.15, Math.pi / 2.0],
        ["上半身3", [0.0, -0.013, -0.295], 0.20, -Math.pi / 2.0],
        ["頭", [0.013, 0.250, 0.032], 0.15, -Math.pi / 2.0]
    ])
    install_wrist_slots(model, [
        ["left", "左手首", "左中指１", "左人指１", "左小指１"],
        ["right", "右手首", "右中指１", "右人指１", "右小指１"]
    ])
    return { model = model eye_height = eye_height eye_offset = eye_offset sole_offset = [0.0, 0.094, 0.052]
        // The skirt's sitting pose; frame is upright with the body.
        set_seated = fn(frame: any, seated: bool) { if skirt.pose { skirt.pose.set_seated(frame, seated) } } }
}

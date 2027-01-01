import { bisket_anime_shading } from "../materials/bisket_anime_shading.mms"
import { mitten_model } from "mitten.mms"
import { flandre_uri, flandre_missing_notice, make_flandre } from "./flandre.mms"
import { vroid_arm_ik_bend_plane_prototype } from "../arm_ik/vroid.mms"
import { ambient_eye_saccades } from "../animations/ambient_eye_saccades.mms"
import { looping_blink } from "../animations/looping_blink.mms"
import { vroid_humanoid_bone_map } from "../humanoid_bone_maps/vroid.mms"
import { lumae_colliders } from "../characters/lumae/colliders.mms"
import { lumae_secondary_motion } from "../characters/lumae/secondary_motion.mms"
import { pose as lumae_relaxed_pose } from "../characters/lumae/poses/000-relaxed.pose.mms"
import { pose as bisket_relaxed_pose } from "../poses/bisket/000-relaxed.pose.mms"
import { relaxed_hands } from "../poses/relaxed_hands.mms"
import { pose as mitten_seated_pose } from "../poses/mitten/floor-seated.pose.mms"
import { miku_secondary_motion, miku_spring_colliders, miku_skirt, prepare_miku_arms, install_miku_equipment } from "./tda_miku_rig.mms"
import { seat_prompt } from "../ui/seat_prompt.mms"
import { detach_avatar_equipment, install_vroid_equipment, share_equipment_slots, LEFT_HAND_MOUNT, RIGHT_HAND_MOUNT } from "./avatar_equipment.mms"
import { skirt_rig } from "../secondary_motion/skirt_rig.mms"
import { miku_humanoid_bone_map } from "../humanoid_bone_maps/tda_miku.mms"
import { health_bar } from "../health_bar.mms"
import { shield_hud } from "../shield_hud.mms"
import { splat_shield } from "../splat_shield.mms"
import { hud } from "../hud.mms"
import { player_hitbox } from "./player_hitbox.mms"
import { xr_controller_model } from "../xr_controller_model.mms"

// The TDA export is in MMD units (~8 cm), about 20 m tall as meters. Its
// GLTF bakes a uniform scale to this height on import, so the rig is meter
// scale like the VRoid avatars; GLB-unit constants multiply by import_scale().
let MIKU_HEIGHT = 1.7
// Eye height in GLB units, measured under the former 0.09 wrapper (1.59 m).
let MIKU_EYE_GLB = 1.59 / 0.09
// Before the GLB loads (a player starting as Miku) assume that old scale.
let MIKU_ASSUMED_SCALE = 0.09
// Below this height the body stays this tall and the whole rig scales down
// instead, shrinking eye spacing, head motion and hands with it. The scale is
// 1 at the boundary, so heights move smoothly into tiny mode.
let TINY_BODY_METERS = 0.5

fn vroid_face() -> any {
    return MorphTargetMap()
        .slot("left_eye_blink", "Fcl_EYE_Close_L")
        .slot("right_eye_blink", "Fcl_EYE_Close_R")
        .slot("viseme_aa", "Fcl_MTH_A")
}

let model_uris = {
    lumae = "assets/components/characters/lumae/lumae.glb"
    miku = "assets/models/local/third_party/TDA_Hatsune_Miku/tda_miku_with_bones.glb"
    succubus = "assets/models/local/succubus.glb"
    flandre = flandre_uri
}
// The model file an avatar choice loads, or null for one built in (Mitten),
// e.g. to check an optional model loads before building a body with it.
export fn avatar_model_uri(choice: str) -> any { return model_uris[choice] }

// pose (Mitten only): "relaxed" starts untracked arms in the relaxed rest
// pose; "seated" starts the whole body in the floor-seated pose, a stand-in
// for sitting in a vehicle seat until a chair pose is captured.
fn make_mitten(model_name: str, track_hands: bool, bucket: any, target_meters: any, pose: any) -> any {
    let children = null
    if pose == "relaxed" { children = [bisket_relaxed_pose()] }
    if pose == "seated" { children = [mitten_seated_pose()] }
    return mitten_model(model_name, { xr = track_hands tail_wag = "canine" material = bisket_anime_shading(bucket)
        target_height = target_meters children = children })
}

fn make_lumae(model_name: str, track_hands: bool, bucket: any, target_meters: any, relaxed: any) -> any {
    let model = GLTF(model_uris.lumae) {
        if target_meters != null { target_height(target_meters) }
        name = model_name
        if track_hands { HandTracking().source("openxr") }
        bisket_anime_shading(bucket)
        vroid_humanoid_bone_map()
        vroid_face()
        lumae_relaxed_pose()
        lumae_colliders()
        lumae_secondary_motion()
    }
    install_vroid_equipment(model)
    return { model = model eye_height = 1.644 sole_offset = [0.0, 0.0687271, 0.1129329] }
}

fn make_miku(model_name: str, track_hands: bool, bucket: any, target_meters: any, relaxed: any) -> any {
    let model = GLTF(model_uris.miku) {
        if target_meters != null { target_height(target_meters) } else { default_height_if_outside(1.0, 3.0, MIKU_HEIGHT) }
        name = model_name
        // The finger chains are mapped in tda_miku.mms; the curl axes are not
        // yet checked against this rig (see miku_rig_report.rs).
        if track_hands { HandTracking().source("openxr") }
        bisket_anime_shading(bucket)
        miku_humanoid_bone_map()
        miku_secondary_motion()
        miku_spring_colliders()
    }
    install_miku_equipment(model)
    return { model = model eye_height = MIKU_EYE_GLB * MIKU_ASSUMED_SCALE import_scale = MIKU_ASSUMED_SCALE skirt = miku_skirt() }
}

fn make_succubus(model_name: str, track_hands: bool, bucket: any, target_meters: any, relaxed: any) -> any {
    let model = GLTF(model_uris.succubus) {
        if target_meters != null { target_height(target_meters) }
        name = model_name
        if track_hands { HandTracking().source("openxr") }
        bisket_anime_shading(bucket)
        vroid_humanoid_bone_map()
        vroid_face()
    }
    install_vroid_equipment(model)
    return { model = model eye_height = 1.659 sole_offset = [0.0, 0.055684, 0.091826] }
}

let factories = { mitten = make_mitten lumae = make_lumae miku = make_miku succubus = make_succubus flandre = make_flandre }

type RooftopPlayerOptions = {
    prefix: str
    local_player: bool
    use_xr: bool
    use_desktop: bool
    avatar: str
    camera_far?: f32
    voice_level?: any
    mouth_tuning?: { center_rms: f32, range_rms: f32, amount: f32 }
    pointer_material?: any
    physics?: bool             // default false
    seated_pose?: bool         // default false
    relaxed_pose?: bool        // default true
    third_person?: bool        // default false
    camera_toggle?: bool       // default true: V (desktop) / Y (XR) toggles third person
    opaque_bucket?: str
    peer_hands?: bool          // default false
    walking_ik?: { stride: f32, step_scale: f32, step_height: f32, step_duration?: f32 }
    mediapipe_legs?: str
    shield_mount?: bool        // default true
    show_health?: bool         // default false
    hud_extra?: any
    health_view?: any
    emote_wheel?: bool         // default true
}

export fn make_rooftop_player(options: RooftopPlayerOptions) -> any {
    let prefix = options.prefix
    let local_player = options.local_player
    let use_xr = options.use_xr
    let use_desktop = options.use_desktop
    let camera_far = options["camera_far"]
    let voice_level = options["voice_level"]
    let mouth_tuning = options["mouth_tuning"]
    let track_hands = local_player && use_xr
    let pointer_material = options["pointer_material"]
    // A non-local player that walks under its own gravity and slides against
    // the world (an NPC), instead of following a peer's replicated root.
    let physical = !local_player && options["physics"] == true
    // The local desktop player walks too: gravity once its capsule is ready.
    // Its scene puts Input (WASD) over locomotion, not over root: Input
    // drives the nearest Transform under it (root, through gravity and velocity).
    let desktop_walker = local_player && use_desktop && !use_xr
    // Mitten bodies start in the relaxed rest pose (arms down) unless
    // relaxed_pose = false, or seated (legs then keep the pose: no crouch or
    // walking IK) when set. Arms rest there whenever their hands aren't
    // tracked (a desktop player, an XR player before the headset is on, as
    // their peers see them); tracked arm IK takes over from it.
    let seated = options["seated_pose"] == true
    let relaxed_pose = null
    if options["relaxed_pose"] != false { relaxed_pose = "relaxed" }
    if seated { relaxed_pose = "seated" }
    let view = { third_person = local_player && options["third_person"] == true }
    let initial_factory = factories[options.avatar]
    let initial_missing = flandre_missing_notice(options.avatar)
    if initial_missing { print(initial_missing) }
    // Optional opaque depth bucket for every body this player wears.
    let bucket = options["opaque_bucket"]
    let initial = initial_factory(prefix + "_model", track_hands, bucket, null, relaxed_pose)
    // MITTENS_HAND_TARGETS=1: a marker on each hand target, where the arm
    // reaches (tracked: the controller; untracked: the simulated hand). The
    // long side points the way the hand points (-Z), the nub is the back of
    // the hand (+Y). Cyan left, magenta right.
    let show_hand_targets = Env.get("MITTENS_HAND_TARGETS") != ""
    fn hand_target_marker(color: vec3) -> any {
        return T {
            Raycastable.disabled()
            Selectable.off()
            T.position(0.0, 0.0, -0.05).scale(0.025, 0.025, 0.12) {
                R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
            }
            T.position(0.0, 0.025, 0.0).scale(0.012, 0.04, 0.012) {
                R.cube() { material C.rgba(1.0, 1.0, 1.0, 1.0) }
            }
        }
    }
    fn pointer_beam() -> any {
        return T.position(0.0, 0.0, -1.25).scale(0.0015, 0.0015, 2.5) {
            R.cube() { pointer_material Raycastable.disabled() C.rgba(1.0, 0.76, 0.25, 1.0) }
        }
    }
    // The arms chase these hand targets (AVC.left_hand_target), each riding
    // its hand's tracked transform: HandProxy's pass-through, which later
    // modes (reach, point, hold) take over (hand-pose-driver-simulation.md).
    // A peer's hands arrive as its XRHand's GripAim pose: say so, so the
    // arms read them in the same hand basis the sender's own arms do
    // (without it the peer's palms faced forward and fingers pointed up).
    // Set by peer_players (peer_hands = true). A scripted NPC's hand targets
    // are already in the hand bone's basis.
    // A peer's hands turn valid when they reach for or hold something and
    // invalid when they stop, so its arms ease between that and rest.
    let peer_hands = !local_player && options["peer_hands"] == true
    let left_proxy = HandProxy.left("[name='" + prefix + "_left_xr_hand']").ease_tracking(peer_hands) {}
    let left = T.position(-0.35, -0.35, -0.25) {
        name = prefix + "_left_target"
        if track_hands {
            Pointer { name = "local_left_pointer" click_max_ray_angle_deg(12.0) click_max_origin_distance(0.16) }
            if pointer_material { pointer_beam() }
        }
        T {
            name = prefix + "_left_hand_ik"
            left_proxy
            if show_hand_targets { hand_target_marker([0.1, 0.9, 1.0]) }
        }
    }
    // Untracked (desktop), the right hand reaches for what the mouse
    // pointer holds or points at among grabbable things.
    let right_proxy = null
    if local_player && use_desktop && !use_xr {
        right_proxy = HandProxy.right("[name='" + prefix + "_right_xr_hand']").pointer("[name='local_desktop_pointer']") {}
    } else {
        right_proxy = HandProxy.right("[name='" + prefix + "_right_xr_hand']").ease_tracking(peer_hands) {}
    }
    let right = T.position(0.35, -0.35, -0.25) {
        name = prefix + "_right_target"
        if track_hands {
            Pointer { name = "local_right_pointer" click_max_ray_angle_deg(12.0) click_max_origin_distance(0.16) }
            if pointer_material { pointer_beam() }
        }
        T {
            name = prefix + "_right_hand_ik"
            right_proxy
            if show_hand_targets { hand_target_marker([1.0, 0.2, 0.8]) }
        }
    }
    // In XR third person, a faint controller where each of your hands is as
    // seen from the view (ViewFollow: your hand relative to your head,
    // carried to the view behind the avatar), so you can see what you're
    // holding and pointing with; hidden in first person.
    let ghosts = { left = null right = null }
    fn show_ghosts() {
        for side in ["left", "right"] {
            let ghost = ghosts[side]
            if ghost { ghost.set_rendered(view.third_person) }
        }
    }
    if track_hands && local_player && use_xr {
        ghosts.left = T {
            name = prefix + "_left_controller_ghost_view"
            Raycastable.disabled()
            ViewFollow.source("[name='" + prefix + "_left_target']")
            xr_controller_model({ hand = "left" opacity = 0.35 name = prefix + "_left_controller_ghost" })
        }
        ghosts.right = T {
            name = prefix + "_right_controller_ghost_view"
            Raycastable.disabled()
            ViewFollow.source("[name='" + prefix + "_right_target']")
            xr_controller_model({ hand = "right" opacity = 0.35 name = prefix + "_right_controller_ghost" })
        }
        // Attached to the rig's root once it exists (below).
        show_ghosts()
    }
    let external_hands = !local_player || !use_xr
    let gait = options["walking_ik"]
    // Webcam legs (tools/mediapipe): the sidecar's address, e.g. "127.0.0.1:7301".
    // The local player's legs then follow the camera under its XR-driven hips.
    let mediapipe_legs = null
    if local_player { mediapipe_legs = options["mediapipe_legs"] }
    // XRHand drives its first Transform child. Keep decorative beams under
    // that tracked frame so their mesh scale cannot reach the hand IK.
    let left_driver = XRHand(true, "Left", "GripAim").external(external_hands) {
        name = prefix + "_left_xr_hand"
        if track_hands && !pointer_material { laser() }
        if peer_hands { external_pose("GripAim") }
        left
    }
    let right_driver = XRHand(true, "Right", "GripAim").external(external_hands) {
        name = prefix + "_right_xr_hand"
        if track_hands && !pointer_material { laser() }
        if peer_hands { external_pose("GripAim") }
        right
    }
    // The local desktop player's hands are external (OpenXR never drives
    // them) but nothing tracks them either: invalid, so their HandProxies
    // simulate them (rest, reach, hold what the mouse grabs). external()
    // alone marks a hand valid, which pinned the arms on these fixed
    // targets held out in front and kept a mouse grab out of the hand.
    // Peers get the simulated hands as tracked ones (hand_pose below).
    if local_player && !use_xr {
        left_driver.set_pose_valid(false)
        right_driver.set_pose_valid(false)
    }
    let root_name = prefix + "_root"
    let default_eye_offset = [0.0, 0.08, 0.12]
    fn eye_offset_for(spec: any) -> vec3 {
        if spec["eye_offset"] != null { return spec.eye_offset }
        return default_eye_offset
    }
    fn build_body(spec: any, choice: str) -> any {
        let avatar = AVC.movement_target("[name='" + root_name + "']") {
            name = prefix + "_avatar"
            left_hand_target("[name='" + prefix + "_left_hand_ik']")
            right_hand_target("[name='" + prefix + "_right_hand_ik']")
            // Desktop owns an authored clip; XR closure comes only from tracking.
            idle_blink(false)
            // Per-model sole landmarks with paper-craft's local gait.
            // Match camera-bearing and camera-free rigs' eye-to-head calibration.
            eye_offset(eye_offset_for(spec))
            crouch_enabled(!seated)
            walking_enabled(!seated)
            // Get low enough and crouching gives way to hands and knees.
            // Scripted NPCs with physics always stand: they have no reason to
            // crawl, and falls and long strides shouldn't put them down.
            if physical { posture("vertical") } else { posture("auto") }
            third_person(view.third_person)
            // Torso spheres keep the pitched body colliding on hands and knees.
            collision_detail("detailed")
            if choice == "miku" {
                // Measured at the boot soles in the weighted ankle frames, in GLB
                // units, so scaled by the baked import scale.
                crouch_sole_offsets(
                    [-0.0065 * spec.import_scale, -1.599 * spec.import_scale, 0.311 * spec.import_scale],
                    [0.0065 * spec.import_scale, -1.599 * spec.import_scale, 0.311 * spec.import_scale])
                crouch_support_margin(0.25)
                arm_ik({ left = { pole_direction = [1.0, -1.5, 0.6] } right = { pole_direction = [-1.0, -1.5, 0.6] } })
                // AVC's own capsule, as every avatar: it follows the body (so
                // the head in room scale), and floor contact and stairs work
                // from it. (A fixed capsule on the play space's origin made
                // walls collide where the origin was, not where you were.)
                avatar_height(spec.eye_height)
            } else {
                crouch_sole_offsets(spec.sole_offset, spec.sole_offset)
                if choice == "flandre" {
                    arm_ik({ left = { pole_direction = [1.0, -1.5, 0.6] } right = { pole_direction = [-1.0, -1.5, 0.6] } })
                } else { arm_ik(vroid_arm_ik_bend_plane_prototype()) }
            }
            WalkingIK {
                if gait {
                    stride(gait.stride) step_scale(gait.step_scale) step_height(gait.step_height)
                    if gait["step_duration"] != null { step_duration(gait.step_duration) }
                } else { step_scale(1.3) }
            }
            if !local_player && !physical { collision_response("read_only") }
            if local_player && choice != "miku" && voice_level && mouth_tuning {
                mouth_open_from_amplitude(voice_level)
                mouth_open_rms_center_range(mouth_tuning.center_rms, mouth_tuning.range_rms)
                mouth_open_amount(mouth_tuning.amount)
                mouth_open_smoothing(16.0)
            }
            initial_yaw(3.14159)
            hand_rotation_smoothing(220.0)
            if mediapipe_legs != null {
                MediaPipeTracking.on().from(mediapipe_legs).legs(true) { name = prefix + "_mediapipe_legs" }
            }
        }
        // A peer's body picks its posture from the replicated head's height
        // over the floor under its feet: say why it changes (a peer seen
        // kneeling while standing on its own machine).
        if !local_player && !physical {
            on(avatar, "PostureChanged", fn(event) {
                let feet = query("[name='" + root_name + "']").world_trs().translation
                print("[peer posture] " + prefix + " " + event.previous + " -> " + event.mode + " (" + event.reason + ") root y " + feet[1])
            })
        }
        return avatar
    }

    let camera = T.position(0.0, 0.08, 0.12) {
        if local_player && use_desktop {
            name = "local_desktop_camera_anchor"
            C3D {
                fov(65.0) near(0.01)
                if camera_far != null { far(camera_far) }
                Pointer {
                    name = "local_desktop_pointer"
                    // From 0.3 m: the wearer's own body doesn't take the
                    // ray (below), so only the head slot's item is nearer.
                    // Items held or put down in reach (about 0.5 m) and on
                    // the thighs and resting wrists can be clicked.
                    Raycast.event_driven().min_distance(0.3) {}
                }
                // Flat only: a small ring on the pointer's ray, which with
                // the pointer locked runs from the view's centre straight
                // ahead, in first and third person. Turned to face the view
                // (a torus lies flat in XZ); 0.5 m out, so a wall nearer
                // than that hides it.
                if !use_xr {
                    T.position(0.0, 0.0, -0.5).rotation(Math.pi / 2.0, 0.0, 0.0) {
                        name = "local_desktop_reticle"
                        Raycastable.disabled()
                        Selectable.off()
                        R.partial_torus(0.004, 0.0005, 0.0, Math.pi * 2.0, 32, 4) {
                            C.rgba(1.0, 1.0, 1.0, 1.0)
                            EM.on().intensity(0.6)
                        }
                    }
                }
            }
        }
        if local_player && use_xr {
            name = "local_xr_camera_anchor"
            CXR { name = prefix + "_xr_camera" if camera_far != null { far(camera_far) } }
        }
    }
    // Every player has a shield mount unless shield_mount = false; a local
    // player wears its built-in shield there (below).
    let shield_mount = null
    if options["shield_mount"] != false {
        shield_mount = T.position(0.0, 0.96, 0.0) { name = prefix + "_shield_mount" }
    }
    // The lay pivot sits between AVC's model frame and the model, so a paused
    // body can be laid down without tipping the root or capsule (downed.mms).
    // It stays at identity whenever AVC is running.
    let lay = { frame = null model_frame = null }
    fn mount_body(avatar: any, spec: any, choice: str) {
        let model_frame = T {
            // The wearer can aim through their own hands and body.
            if track_hands { Raycastable.disabled() Selectable.off() }
            // A desktop wearer aims through their own body too (the mouse
            // ray starts at the camera, behind or inside it); what's worn in
            // the equipment slots stays clickable (avatar_equipment's slot
            // anchors are Raycastable).
            if local_player && !track_hands { Raycastable.disabled() }
        }
        let lay_frame = T { name = prefix + "_lay" }
        let model_mount = spec.model
        if spec["staging"] {
            model_mount = spec.staging
            model_mount.update_transform([0, 0, 0])
        }
        // The imported scene already includes its axis conversion, as in the cafeteria.
        lay_frame.attach(model_mount)
        model_frame.attach(lay_frame)
        lay.frame = lay_frame
        lay.model_frame = model_frame
        avatar.attach(model_frame)
        if spec["skirt"] {
            on(avatar, "PostureChanged", fn(event) {
                if spec["skirt_rig"] { spec.skirt_rig.set_seated(lay_frame, event.mode == "seated") }
            })
        }
        if shield_mount {
            model_frame.attach(shield_mount)
            // Others' shields follow the solved chest. The local player's own
            // stands or lies with their posture instead: the tracked chest
            // can tip it flat while the player stands.
            if local_player {
                fn level_shield(mode: str) {
                    if mode == "horizontal" { shield_mount.update_transform([0.0, 0.5, 0.0], [Math.pi / 2.0, 0.0, 0.0]) }
                    else { shield_mount.update_transform([0.0, 0.96, 0.0], [0.0, 0.0, 0.0]) }
                }
                level_shield("vertical")
                on(avatar, "PostureChanged", fn(event) { level_shield(event.mode) })
            } else {
                avatar.bind_body_mount(shield_mount)
            }
        }
        avatar.attach(left_driver)
        avatar.attach(right_driver)
        if local_player {
            // The desktop camera faces back along Miku's converted axes.
            let yaw = 0.0
            if choice == "miku" && use_desktop && !use_xr { yaw = Math.pi }
            camera.update_transform(eye_offset_for(spec), [0.0, yaw, 0.0])
            avatar.attach(camera)
            if use_xr {
                if choice == "flandre" {
                    let tracker = XREyeTracking.on().priority(["openxr", "htc", "vrchat_osc"])
                        .rotation_limits(0.16, 0.16, 0.16, 0.16)
                    avatar.attach(tracker)
                } else {
                    let tracker = XREyeTracking.on().priority(["htc", "vrchat_osc"])
                        .enable_pupil_direction_tracking(false)
                    avatar.attach(tracker)
                }
            }
        }
    }

    fn animate_face(model: any, avatar: any, choice: str) {
        if choice != "flandre" || !track_hands {
            let eyes = ["[name='J_Adj_L_FaceEye']", "[name='J_Adj_R_FaceEye']"]
            if choice == "flandre" { eyes = ["[name='左目']", "[name='右目']"] }
            let left_eye = model.query(eyes[0])
            let right_eye = model.query(eyes[1])
            if left_eye && right_eye { avatar.attach(ambient_eye_saccades(left_eye, right_eye, 2.0)) }
        }
        if local_player && !use_xr { avatar.attach(looping_blink(model, 2.0)) }
    }

    // Once its model is initialized; every avatar with a skirt is set up here.
    fn install_skirt(spec: any) {
        if spec["skirt"] { spec.skirt_rig = skirt_rig(spec.model, spec.skirt) }
    }

    let avatar = build_body(initial, options.avatar)
    mount_body(avatar, initial, options.avatar)
    on(initial.model, "GLTFInitialized", fn(event) {
        install_skirt(initial)
        animate_face(event.gltf, avatar, options.avatar)
        if !track_hands { relaxed_hands(event.gltf) }
    })
    let head = T.position(0.0, initial.eye_height, 0.0) { name = prefix + "_head_target" avatar }
    // The local player's ears for spatial audio: on the tracked head in XR,
    // on the desktop camera otherwise. Each avatar rebuilds the head target,
    // so the observer moves to the new one.
    let ears = null
    if local_player {
        ears = T { name = prefix + "_audio_observer" AudioObserver {} }
        if use_xr { head.attach(ears) } else { camera.attach(ears) }
    }
    let label = Text { prefix C.rgba(0.12, 0.14, 0.20, 1.0) }
    let health = null
    let shield_meter = null
    let health_view = null
    let head_display = null
    let hit_zone = null
    let hitbox = null
    if options["show_health"] == true {
        health = health_bar(Text.sdf(true) { "HEALTH" font_size(0.65) C.rgba(1.0, 1.0, 1.0, 1.0) Unlit {} })
        if local_player {
            if shield_mount {
                shield_meter = shield_hud()
                health.add_stacked(shield_meter)
            }
            // hud_extra: optional content beside the health bar, in metres.
            let hud_extra = options["hud_extra"]
            health_view = hud(prefix + "_health_hud", [0.0, 0.34, -1.10], T {
                T.scale(0.043, 0.043, 0.043) {
                    health
                }
                if hud_extra { hud_extra }
            })
            // XR renders the tracked target pose. Desktop uses the mapped camera.
            if use_xr { head_display = health_view } else { camera.attach(health_view) }
        } else {
            let viewer = options["health_view"]
            let yaw = Math.pi
            if viewer { yaw = 0.0 }
            // Take position from the peer's head and yaw from the local view.
            let overhead = TOP.fork_trs().sample_ancestor("translation", 0).extract_yaw().drop("scale") {
                T.position(0.0, 0.37, 0.0).rotation(0.0, yaw, 0.0).scale(0.055, 0.055, 0.055) {
                    name = prefix + "_health_overhead"
                    health
                    T.position(-5.0, 3.0, 0.12).scale(1.5, 1.5, 1.5) { label }
                }
            }
            head_display = overhead
            if viewer { head_display = TOP.parent(viewer) { overhead } }
            hitbox = player_hitbox(prefix + "_player_hit_zone")
            hit_zone = hitbox.zone
            on(initial.model, "GLTFInitialized", fn(event) { hitbox.tag_model(event.gltf) })
        }
    }
    if head_display { head.attach(head_display) }
    if hitbox { head.attach(hitbox.root) }
    // The local player's built-in shield: worn from the start on the shield
    // mount, blue, recovering by itself (energy_sheild.mms). Power-ups
    // (shield_power_ups.mms) refill it or add red and yellow layers; the
    // scene's health (local_health, shared_player_health) routes hits to
    // it. Others' players and NPCs bring their own (peer copies, NPC shields).
    let shield = null
    if local_player && shield_mount {
        shield = splat_shield(prefix + "_shield", 2.0, { worn = true })
        shield_mount.attach(shield)
        let meter = shield_meter
        let listener = null
        if meter { listener = fn(total, show) { meter.set_layers(shield.layers(), show) } }
        shield.set_worn(true, false, listener)
    }
    let xr_rider = null
    if local_player && use_xr {
        xr_rider = Rider.anchor("#local_xr_camera_anchor").movement_root("#local_root").input("#local_xr_locomotion") {
            name = "local_xr_rider"
        }
    }
    let root = T {
        name = root_name
        if pointer_material { pointer_material }
        // Voice capture belongs to the player across body replacements.
        if local_player { voice_level }
        if local_player && use_xr {
            xr_rider
        }
        if local_player && use_desktop {
            Rider.anchor("#local_desktop_camera_anchor").movement_root("#local_root").input("/#local_desktop_locomotion") {
                name = "local_desktop_rider"
            }
        }
        if local_player || !health {
            T.position(-0.25, 2.2, 0.0).scale(0.1, 0.1, 0.1) { label }
        }
    }
    let driver = PoseInput {}
    let gamepad = null
    if local_player && use_xr {
        // Flight starts off; scenes with STA rockets grant it while a rocket
        // is on each thigh (require_leg_rockets_for_flight).
        gamepad = InputXRGamepad.emote_wheel(options["emote_wheel"] != false) {
            name = "local_xr_locomotion" locomotion() speed(1.875) enable_flying(false)
        }
        driver = InputXR.on() { gamepad }
    }
    driver.attach(head)
    root.attach(driver)
    if ghosts.left {
        root.attach(ghosts.left)
        root.attach(ghosts.right)
    }
    let locomotion = root
    let gravity = null
    let velocity = null
    if track_hands || physical || desktop_walker {
        velocity = Velocity { name = prefix + "_velocity" root }
        gravity = Gravity.enabled(false) { name = prefix + "_gravity" velocity }
        locomotion = gravity
    }
    fn enable_gravity_when_ready(body: any) {
        if !gravity { return }
        on(body, "DataEvent", fn(event) {
            if event == "CapsuleReady" { gravity.set_enabled(true) }
        })
        if body.capsule_ready() { gravity.set_enabled(true) }
    }
    enable_gravity_when_ready(avatar)
    // The table returned at the end, for the swap to update (see rig).
    let exported = { rig = null }
    let state = { head = head avatar = avatar model = initial.model choice = options.avatar height = null pending = null avatar_timeout = null changed = null capsule = null remote_height = null equipment_share = null }
    if xr_rider {
        // Changing avatars changes the head.
        let prompt = seat_prompt("local_seat_prompt", xr_rider, fn() -> any { return state.head })
        root.attach(prompt)
    }
    let held = { left = false right = false desktop = false mounted = false }
    fn holding_item() -> bool { return held.left || held.right || held.desktop }
    fn can_swap(report: any) -> bool {
        if held.mounted { report("Dismount to switch avatars") return false }
        if holding_item() { report("Release held items first") return false }
        return true
    }

    // The cameras, hands, capsule and stick locomotion follow the root's scale.
    fn apply_rig_scale(scale: f32) {
        let pose = root.trs()
        root.trs({ translation = pose.translation rotation_quat_xyzw = pose.rotation_quat_xyzw scale = [scale, scale, scale] })
    }
    fn finish_avatar_load() {
        state.pending = null
        state.avatar_timeout.bypass(true)
    }
    fn cancel_avatar_load() {
        if state.pending {
            state.pending.staging.remove_subtree()
            finish_avatar_load()
        }
    }
    state.avatar_timeout = on(world, "FrameTick", fn(event) {
        let pending = state.pending
        if !pending { return }
        pending.elapsed = pending.elapsed + event.dt_sec
        if pending.elapsed < 8.0 { return }
        cancel_avatar_load()
        pending.report(pending.choice + " load timed out. Current avatar kept.", false)
    })
    state.avatar_timeout.bypass(true)
    fn select_avatar(choice: str, report: any) {
        // A remote body is built at the peer's height, so tiny peers get the
        // same body and rig scale they see themselves.
        let target_meters = state.remote_height
        if local_player { target_meters = AvatarSettings.height.meters() }
        if state.pending {
            if state.pending.choice == choice && state.pending.height == target_meters {
                report("Loading " + choice + "…")
                return
            }
            cancel_avatar_load()
        }
        if choice == state.choice && target_meters == state.height { report(choice + " is active", true) return }
        if !factories[choice] { report("Avatar unavailable", false) return }
        let missing = flandre_missing_notice(choice)
        if missing {
            if !local_player { print(missing) }
            report(missing, false)
            return
        }
        if !can_swap(report) { return }
        // Load and validate away from the play area while the live body and camera stay mounted.
        let model_meters = target_meters
        let rig_scale = 1.0
        if target_meters != null && target_meters < TINY_BODY_METERS {
            model_meters = TINY_BODY_METERS
            rig_scale = target_meters / TINY_BODY_METERS
        }
        let factory = factories[choice]
        let spec = factory(prefix + "_model", track_hands, bucket, model_meters, relaxed_pose)
        let share = state.equipment_share
        if share { share_equipment_slots(spec.model, share.mounts, share.base) }
        let probe = spec.model
        let staging = T.position(0.0, -10000.0, 0.0) { probe }
        spec.staging = staging
        state.pending = { staging = staging elapsed = 0.0 choice = choice height = target_meters report = report }
        state.avatar_timeout.bypass(false)
        on(probe, "GLTFInitialized", fn(event) {
            if !state.pending || state.pending.staging != staging { return }
            if !can_swap(report) {
                staging.remove_subtree()
                finish_avatar_load()
                return
            }
            let scale = event.gltf.import_scale()
            if choice == "miku" {
                spec.import_scale = scale
                spec.eye_height = MIKU_EYE_GLB * spec.import_scale
            } else {
                let sole = spec.sole_offset
                spec.sole_offset = [sole[0] * scale, sole[1] * scale, sole[2] * scale]
                spec.eye_height = spec.eye_height * scale
                if spec["eye_offset"] != null {
                    let offset = spec.eye_offset
                    spec.eye_offset = [offset[0] * scale, offset[1] * scale, offset[2] * scale]
                }
            }
            if choice == "miku" && !prepare_miku_arms(event.gltf, spec.import_scale) {
                staging.remove_subtree()
                finish_avatar_load()
                report("Miku rig unavailable", false)
                return
            }
            install_skirt(spec)
            let body = build_body(spec, choice)
            if gravity { gravity.set_enabled(false) }
            enable_gravity_when_ready(body)
            if choice != "miku" { animate_face(spec.model, body, choice) }
            if !track_hands { relaxed_hands(spec.model) }
            if hitbox { hitbox.tag_model(spec.model) }
            // Move the camera and hands before disposing of their old rig.
            mount_body(body, spec, choice)
            // AVC splices its head bone under the pose target, so that target
            // must be retired with the old AVC to remove the entire old rig.
            let next_head = T { name = prefix + "_head_target" body }
            if ears && use_xr { next_head.attach(ears) }
            if state.capsule { state.capsule.remove_subtree() state.capsule = null }
            next_head.trs(state.head.trs())
            if local_player && !use_xr { next_head.update_transform([0.0, spec.eye_height, 0.0]) }
            driver.attach(next_head)
            if head_display { next_head.attach(head_display) }
            if hitbox { next_head.attach(hitbox.root) }
            detach_avatar_equipment(state.head)
            state.head.remove_subtree()
            state.head = next_head
            if exported.rig {
                exported.rig.head = next_head
                exported.rig.model = spec.model
            }
            state.avatar = body
            state.model = spec.model
            state.choice = choice
            state.height = target_meters
            finish_avatar_load()
            apply_rig_scale(rig_scale)
            if state.changed { state.changed(next_head, spec.model, choice) }
            report(choice + " is active", true)
        })
        root.attach(staging)
        report("Loading " + choice + "…")
    }
    fn apply_desired_height(report: any) {
        let choice = state.choice
        if state.pending { choice = state.pending.choice }
        select_avatar(choice, report)
    }
    fn desired_height() -> f32 { return AvatarSettings.height.meters() }
    // Remote players only: the peer's desired height, or null for the model default.
    fn set_remote_height(height: any, report: any) {
        if local_player || height == state.remote_height { return }
        state.remote_height = height
        apply_desired_height(report)
    }
    // Local players: false lets go of any seat or deck (the attachment ends
    // the connection on its next tick) and keeps the player from mounting or
    // boarding until set back to true.
    fn set_riding_enabled(value: bool) {
        for name in ["#local_xr_rider", "#local_desktop_rider"] {
            let rider = query(name)
            if rider { rider.set_enabled(value) }
        }
    }
    if local_player {
        // Counted: sitting down on a train ends the ride on its deck after
        // the one on the seat has started.
        let rides = { count = 0 }
        on_global("MountStarted", fn(event) {
            rides.count = rides.count + 1
            held.mounted = true
        })
        on_global("MountEnded", fn(event) {
            rides.count = Math.max(rides.count - 1, 0)
            held.mounted = rides.count > 0
        })
    }
    fn watch_pointer(pointer: any, key: str) {
        on(pointer, "PointerGrabbed", fn(event) { held[key] = true })
        on(pointer, "PointerReleased", fn(event) { held[key] = false })
    }
    fn blink(slot: str) -> f32 {
        if state.choice == "miku" { return 0.0 }
        return state.model.morph_weight(slot)
    }
    fn head_pose() -> any { return state.head.trs() }
    // A hand ("left" or "right") as peers should show it, in the root's
    // space: the tracked pose, else where a desktop hand is reaching or
    // holding; null when it's at rest.
    fn hand_pose(side: str) -> any {
        let driver = right_driver
        let tracked = right
        let proxy = right_proxy
        if side == "left" { driver = left_driver tracked = left proxy = left_proxy }
        if driver.pose_valid() { return tracked.trs() }
        return proxy.simulated_pose()
    }
    fn third_person_enabled() -> bool { return view.third_person }
    fn set_third_person(enabled: bool) {
        if view.third_person == enabled { return }
        view.third_person = enabled
        state.avatar.set_third_person(enabled)
        show_ghosts()
        emit_data(root, "AvatarCameraViewChanged")
    }
    fn toggle_camera_view() { set_third_person(!view.third_person) }
    // The local player's camera toggle: V on desktop, Y in XR, unless
    // camera_toggle = false. A scene that uses those keys for something
    // else at times (the remote headset's Y leaves its camera) gives
    // block_camera_toggle a function returning true while it has them.
    let camera_toggle = { guard = null }
    fn toggle_from_input() {
        if camera_toggle.guard && camera_toggle.guard() { return }
        toggle_camera_view()
    }
    fn block_camera_toggle(guard: any) { camera_toggle.guard = guard }
    if local_player && options["camera_toggle"] != false {
        if use_desktop {
            on_global("KeyUp", fn(event) { if event.code == "KeyV" { toggle_from_input() } })
        }
        if use_xr {
            on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { toggle_from_input() } })
        }
    }
    fn avatar_id() -> str { return state.choice }
    fn flying() -> bool {
        if gamepad { return gamepad.flying() }
        return false
    }
    fn set_remote_desktop_head(enabled: bool) { if !local_player { driver.set_desktop_head(enabled) } }
    fn set_remote_flying(enabled: bool) { if !local_player { driver.set_flying(enabled) } }
    fn on_avatar_changed(callback: any) { state.changed = callback }
    fn bind_avatar() { if state.changed { state.changed(state.head, state.model, state.choice) } }
    // The rig's head and model fields follow each avatar swap (the old head
    // target is removed with its body), so callers reading rig.head each
    // time get the current one.
    let rig = {
        dispose = fn() { cancel_avatar_load() state.avatar_timeout.remove() }
        root = root locomotion = locomotion velocity = velocity gravity = gravity head = head left = left right = right model = initial.model
        left_driver = left_driver right_driver = right_driver label = label health = health health_view = health_view hit_zone = hit_zone
        shield_mount = shield_mount shield_meter = shield_meter shield = shield
        select_avatar = select_avatar watch_pointer = watch_pointer blink = blink head_pose = head_pose hand_pose = hand_pose
        apply_desired_height = apply_desired_height toggle_camera_view = toggle_camera_view
        block_camera_toggle = block_camera_toggle
        desired_height = desired_height set_remote_height = set_remote_height
        set_riding_enabled = set_riding_enabled
        // Share this avatar's equipment slots (avatar_equipment's
        // share_equipment_slots), now and for every avatar swapped in.
        share_equipment = fn(mounts, base) {
            state.equipment_share = { mounts = mounts base = base }
            share_equipment_slots(state.model, mounts, base)
            if !local_player { return }
            // Which hand a pointer holds things in; a desktop mouse uses the
            // right one (right_proxy).
            mounts.set_hands(fn(pointer: any) -> any {
                if !track_hands { return base + RIGHT_HAND_MOUNT }
                if pointer == left.query("#local_left_pointer") { return base + LEFT_HAND_MOUNT }
                if pointer == right.query("#local_right_pointer") { return base + RIGHT_HAND_MOUNT }
                return null
            })
        }
        // false holds the legs in their authored pose (seated); true walks.
        set_legs_enabled = fn(enabled) { state.avatar.set_legs_enabled(enabled) }
        // For downed.mms: the current body, head target and model, the lay
        // pivot, and the XR head driver and stick locomotion (null off XR).
        avatar = fn() { return state.avatar }
        head_target = fn() { return state.head }
        current_model = fn() { return state.model }
        lay = lay
        xr_input = fn() { if local_player && use_xr { return driver } return null }
        // The local XR player's CameraXR (null otherwise), e.g. to make it the
        // active headset camera again after looking through another.
        xr_camera = fn() { return camera.query("[name='" + prefix + "_xr_camera']") }
        gamepad = gamepad
        flying = flying set_remote_flying = set_remote_flying
        set_remote_desktop_head = set_remote_desktop_head
        camera_view = { enabled = third_person_enabled set = set_third_person }
        avatar_id = avatar_id on_avatar_changed = on_avatar_changed bind_avatar = bind_avatar cancel_avatar_load = cancel_avatar_load
    }
    exported.rig = rig
    return rig
}

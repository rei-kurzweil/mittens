// Lying down when a player or NPC is downed, and getting back up.
//
// AvatarControl hangs the body from the head target and splits the head off
// onto it, so the whole avatar goes wherever that target goes. Lying down:
//   1. pauses AVC's solvers (AVC.set_paused), so nothing re-poses the body;
//   2. puts the head target where the head lands if the body toppled about
//      its feet: backwards ("back"), or onto its right side ("side");
//   3. rotates the body, about that head point in the body's own frame, by the
//      same fall, so the feet stay where they stood and the neck still meets
//      the head;
//   4. bends the limbs. Only legs and arms: the head follows the head target,
//      and bending the spine would pull the neck away from it.
// The local XR player's view is held at the head (InputXR.lock_head), with a
// quarter of their head's turn let through; the marker it's held at rides
// the player's root, so a body downed in the air falls with its view. Stick
// and desktop movement stop. A body downed in the air keeps its velocity and
// falls; one on the ground stops.
// Getting up puts every touched bone back as it was, unpauses AVC and
// returns the view.
//
// Pose angles are rest-relative Euler rotations (radians) for VRoid J_Bip
// bones. Signs assume the model faces +Z. Zero offsets on the feet clear the
// ankle rotations left by the paused leg solver, including the crawl pose.
let POSES = {
    back = [
        ["J_Bip_L_UpperArm", [0.0, 0.0, -1.15]],
        ["J_Bip_R_UpperArm", [0.0, 0.0, 1.15]],
        ["J_Bip_L_LowerLeg", [0.15, 0.0, 0.0]],
        ["J_Bip_R_LowerLeg", [0.15, 0.0, 0.0]],
        ["J_Bip_L_Foot", [0.0, 0.0, 0.0]],
        ["J_Bip_R_Foot", [0.0, 0.0, 0.0]],
    ]
    side = [
        ["J_Bip_L_UpperLeg", [-1.3, 0.0, 0.0]],
        ["J_Bip_R_UpperLeg", [-1.1, 0.0, 0.0]],
        ["J_Bip_L_LowerLeg", [1.6, 0.0, 0.0]],
        ["J_Bip_R_LowerLeg", [1.5, 0.0, 0.0]],
        ["J_Bip_L_Foot", [0.0, 0.0, 0.0]],
        ["J_Bip_R_Foot", [0.0, 0.0, 0.0]],
        ["J_Bip_L_UpperArm", [-0.7, 0.0, -1.0]],
        ["J_Bip_R_UpperArm", [-0.7, 0.0, 1.0]],
        ["J_Bip_L_LowerArm", [0.0, -1.1, 0.0]],
        ["J_Bip_R_LowerArm", [0.0, 1.1, 0.0]],
    ]
}
// Raises the fallen head so the head and torso rest on the ground.
let LIFT = 0.12
// How much of the headset's motion a downed XR player's view follows.
let VIEW_TRANSLATION_FOLLOW = 0.0
let VIEW_ROTATION_FOLLOW = 0.25
// ragdoll_down: the most seconds the body moves before its pose holds, the
// shove (m/s at the chest) that tips it over, and how far below the head to
// look for the floor.
let RAGDOLL_SECONDS = 8.0
let RAGDOLL_PUSH = 1.5
let RAGDOLL_FLOOR_SEARCH = 30.0
// An NPC's ragdoll can be picked up: a hand grabbing one of these points
// (part, the bone carrying it, pickup radius in metres) pulls that part of
// the body after it, with one hand or two. Behind a downed raider's gun
// (its pickup is 185), ahead of most else.
let GRAB_POINTS = [
    ["hips", "J_Bip_C_Hips", 0.14],
    ["chest", "J_Bip_C_Chest", 0.14],
    ["head", "J_Bip_C_Head", 0.11],
    ["left_elbow", "J_Bip_L_LowerArm", 0.06],
    ["right_elbow", "J_Bip_R_LowerArm", 0.06],
    ["left_hand", "J_Bip_L_Hand", 0.07],
    ["right_hand", "J_Bip_R_Hand", 0.07],
    ["left_knee", "J_Bip_L_LowerLeg", 0.07],
    ["right_knee", "J_Bip_R_LowerLeg", 0.07],
    ["left_foot", "J_Bip_L_Foot", 0.07],
    ["right_foot", "J_Bip_R_Foot", 0.07],
]
let GRAB_PRIORITY = 180.0
// Once a body has been held, it's taken away this long after the last hand
// lets go (hidden until it gets up).
let DESPAWN_AFTER_RELEASE = 15.0

fn qmul(a, b) {
    return [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]]
}
fn qconj(q) { return [-q[0], -q[1], -q[2], q[3]] }
fn qrot(q, v) {
    let p = qmul(qmul(q, [v[0], v[1], v[2], 0.0]), qconj(q))
    return [p[0], p[1], p[2]]
}
fn axis_angle(axis, angle) {
    let s = Math.sin(angle / 2.0)
    return [axis[0] * s, axis[1] * s, axis[2] * s, Math.cos(angle / 2.0)]
}
fn sub(a, b) { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a, b) { return [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }

// The head's level forward direction (heads look along -Z).
fn level_forward(q) {
    let f = qrot(q, [0.0, 0.0, -1.0])
    let length = Math.sqrt(f[0] * f[0] + f[2] * f[2])
    if length < 0.0001 { return [0.0, 0.0, -1.0] }
    return [f[0] / length, 0.0, f[2] / length]
}

// The world rotation of the fall. Backwards turns up into -forward (the face
// ends up looking at the sky); sideways turns up into the right.
fn fall_rotation(kind, forward) {
    let right = [-forward[2], 0.0, forward[0]]
    if kind == "side" { return axis_angle(forward, Math.pi / 2.0) }
    return axis_angle(right, Math.pi / 2.0)
}

// kind: "back" or "side". controls (optional): { desktop } for a local
// desktop player's movement (an XR player's stick is player.gamepad).
// Returns false when the player is already down or has no body yet.
export fn lie_down(player, kind, controls) {
    if player["downed"] { return false }
    let avatar = player.avatar()
    let head = player.head_target()
    let lay = player.lay
    if !avatar || !head || !lay.frame { return false }
    if kind != "side" { kind = "back" }
    avatar.set_paused(true)

    let pose = head.world_trs()
    let h = pose.translation
    let forward = level_forward(pose.rotation_quat_xyzw)
    let yaw = axis_angle([0.0, 1.0, 0.0], Math.atan2(-forward[0], -forward[2]))
    let fall = fall_rotation(kind, forward)
    // Topple about the point on the ground under the head.
    let ground = player.root.world_trs().translation[1]
    let feet = [h[0], ground, h[2]]
    let landed = add(add(feet, qrot(fall, sub(h, feet))), [0.0, LIFT, 0.0])
    let landed_rotation = qmul(fall, yaw)

    // The body frame follows the head's translation and holds its yaw while
    // paused, so the same fall expressed in that frame lays it down about
    // the head point.
    let body = lay.model_frame.world_trs()
    let inverse = qconj(body.rotation_quat_xyzw)
    let pivot = qrot(inverse, sub(h, body.translation))
    let turn = qmul(qmul(inverse, fall), body.rotation_quat_xyzw)
    lay.frame.trs({ translation = sub(pivot, qrot(turn, pivot)) rotation_quat_xyzw = turn scale = [1.0, 1.0, 1.0] })

    let state = { standing = pose marker = null bones = [] controls = null }
    let xr = player.xr_input()
    if xr {
        // Under the root, at the landed pose in its frame (as the desktop
        // head target is), so the view falls with the body.
        let root = player.root.world_trs()
        let unturn = qconj(root.rotation_quat_xyzw)
        let marker = T { name = "downed_view" }
        player.root.attach(marker)
        marker.trs({ translation = qrot(unturn, sub(landed, root.translation))
            rotation_quat_xyzw = qmul(unturn, landed_rotation) scale = [1.0, 1.0, 1.0] })
        xr.lock_head(marker, VIEW_TRANSLATION_FOLLOW, VIEW_ROTATION_FOLLOW)
        state.marker = marker
    } else {
        head.world_trs({ translation = landed rotation_quat_xyzw = landed_rotation scale = [1.0, 1.0, 1.0] })
    }
    if player.gamepad { player.gamepad.disable() }
    if controls && controls["desktop"] { controls.desktop.disable() }
    state.controls = controls
    if player.velocity && player.velocity.grounded() { player.velocity.reset() }

    let model = player.current_model()
    for entry in POSES[kind] {
        let bone = model.query("[name='" + entry[0] + "']")
        if bone {
            state.bones.push([bone, bone.trs()])
            bone.rest_relative_rotation(entry[1])
        }
    }
    player.downed = state
    return true
}

// Going down as a ragdoll instead (docs/draft/particle-ragdolls.md), for a
// body without a local XR view (an NPC): it falls under its own weight,
// shoved over backwards ("back") or to its right ("side"), onto a floor plane
// at the ground under its head. Once it stops moving (RAGDOLL_SECONDS at
// most) the pose holds, until a hand or an impact moves it again, the
// root moves under the body (RagdollSystem) and the body's fall carries on
// as the root's velocity: a body still dropping off something keeps going,
// one at rest stays put. Returns false when the player is already down or has
// no body yet.
//
// Players can pick the body up by its GRAB_POINTS (with either hand, or
// both). While held it keeps moving; DESPAWN_AFTER_RELEASE seconds after the
// last hand lets go it is hidden, until get_up.
export fn ragdoll_down(player, kind) {
    return ragdoll_down_with_controls(player, kind, null, true, null)
}

// A peer's copy of a body its owner put down with ragdoll_down: the same
// fall, without grab points. start: { velocity, push } as the owner's
// (ragdoll_start), or null when they aren't known yet (then it drops where it
// stands; see ragdoll_shove). ragdoll_sync.mms keeps the two together.
export fn ragdoll_follow(player, kind, start) {
    if !start { start = { velocity = [0.0, 0.0, 0.0] push = [0.0, 0.0, 0.0] } }
    return ragdoll_down_with_controls(player, kind, null, false, start)
}
export fn is_ragdoll(player) {
    let state = player["downed"]
    return state != null && state["ragdoll"] != null
}
// How a ragdoll's fall began: { velocity, push } (world, m/s), or null.
export fn ragdoll_start(player) {
    if !is_ragdoll(player) { return null }
    return player.downed.start
}
// The owner's start, for a body already falling without one.
export fn ragdoll_shove(player, start) {
    if !is_ragdoll(player) { return }
    let state = player.downed
    state.ragdoll.launch(start.velocity)
    state.ragdoll.push(state.push_at, start.push)
    state.start = start
}

fn add_grab_points(player, ragdoll, state) {
    let model = player.current_model()
    if !model { return }
    for point in GRAB_POINTS {
        let bone = model.query("[name='" + point[1] + "']")
        if bone {
            let handle = T {
                name = "ragdoll_grip_" + point[0]
                Selectable.off()
                Grabbable {}
                Zone.sphere(point[2]) { Raycastable.drag_only() { interaction_priority(GRAB_PRIORITY) } }
            }
            bone.attach(handle)
            state.grips.push({ handle = handle part = point[0] held = false })
        }
    }
    state.grab_binding = on(world, "PointerGrabbed", fn(event) {
        for grip in state.grips {
            if event.target == grip.handle && ragdoll.is_alive() {
                ragdoll.grab(grip.part, grip.handle)
                grip.held = true
                state.held = true
                state.released_for = 0.0
            }
        }
    })
    state.release_binding = on(world, "PointerReleased", fn(event) {
        for grip in state.grips {
            if event.target == grip.handle {
                if ragdoll.is_alive() { ragdoll.release(grip.handle) }
                grip.held = false
                // Back on its bone (letting go kept it where the hand was).
                grip.handle.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
            }
        }
    })
}

fn remove_grab_points(state) {
    if state.grab_binding { state.grab_binding.remove() state.grab_binding = null }
    if state.release_binding { state.release_binding.remove() state.release_binding = null }
    for grip in state.grips { if grip.handle.is_alive() { grip.handle.remove_subtree() } }
    state.grips = []
}

// Counted on the body's frame tick: time since the last hand let go of a
// body that has been held. Hides the body once it reaches the limit.
fn track_release(player, state, ragdoll, dt) {
    if !state.held || state.despawned { return }
    if ragdoll.grab_count() > 0 {
        state.released_for = 0.0
        return
    }
    state.released_for = state.released_for + dt
    if state.released_for < DESPAWN_AFTER_RELEASE { return }
    state.despawned = true
    remove_grab_points(state)
    if player.lay.model_frame { player.lay.model_frame.set_rendered(false) }
}

// While the body moves by itself its root waits where it stood: it has no
// contacts then (AvatarControl), so gravity would drop it through the floor.
fn hold_root(player, held) {
    if held && player.velocity { player.velocity.reset() }
    if player["gravity"] { player.gravity.set_enabled(!held) }
}

fn ragdoll_down_with_controls(player, kind, controls, grabbable, start) {
    if player["downed"] { return false }
    let avatar = player.avatar()
    let head = player.head_target()
    if !avatar || !head { return false }
    avatar.set_paused(true)

    let pose = head.world_trs()
    let h = pose.translation
    let forward = level_forward(pose.rotation_quat_xyzw)
    let push = [-forward[0] * RAGDOLL_PUSH, 0.0, -forward[2] * RAGDOLL_PUSH]
    if kind == "side" { push = [-forward[2] * RAGDOLL_PUSH, 0.0, forward[0] * RAGDOLL_PUSH] }
    let ground = player.root.world_trs().translation[1]
    let velocity = [0.0, 0.0, 0.0]
    if player.velocity {
        velocity = player.velocity.linear()
        if !player.velocity.grounded() {
            ground = h[1] - RAGDOLL_FLOOR_SEARCH
            let hit = Physics.raycast(h, [0.0, -1.0, 0.0], RAGDOLL_FLOOR_SEARCH, player.root)
            if hit { ground = h[1] - hit.distance }
        }
    }
    if start {
        velocity = start.velocity
        push = start.push
    }
    let push_at = [h[0], ground + (h[1] - ground) * 0.75, h[2]]
    let ragdoll = Ragdoll.max_seconds(RAGDOLL_SECONDS).floor(ground)
    avatar.attach(ragdoll)
    ragdoll.launch(velocity)
    ragdoll.push(push_at, push)

    // The head target carries the body while it falls; get_up puts it back
    // where it was on the root.
    let state = { standing = pose standing_local = head.trs() marker = null bones = [] controls = controls
        ragdoll = ragdoll handoff = null was_frozen = false
        floor = ground push_at = push_at start = { velocity = velocity push = push }
        grips = [] grab_binding = null release_binding = null held = false released_for = 0.0 despawned = false }
    if grabbable { add_grab_points(player, ragdoll, state) }
    hold_root(player, true)
    state.handoff = on(world, "FrameTick", fn(event) {
        if !ragdoll.is_alive() {
            state.handoff.remove()
            state.handoff = null
            // The NPC was removed with its body: its world listeners too.
            remove_grab_points(state)
            return
        }
        track_release(player, state, ragdoll, event.dt_sec)
        let frozen = ragdoll.frozen()
        if frozen != state.was_frozen { hold_root(player, !frozen) }
        if frozen && !state.was_frozen && player.velocity {
            let v = ragdoll.velocity()
            let linear = player.velocity.linear()
            player.velocity.translate([v[0] - linear[0], v[1] - linear[1], v[2] - linear[2]])
        }
        state.was_frozen = frozen
    })
    if player.gamepad { player.gamepad.disable() }
    if controls && controls["desktop"] { controls.desktop.disable() }
    player.downed = state
    return true
}

export fn get_up(player) {
    let state = player["downed"]
    if !state { return false }
    player.downed = null
    if state["ragdoll"] {
        if state.handoff { state.handoff.remove() }
        remove_grab_points(state)
        if state.despawned && player.lay.model_frame { player.lay.model_frame.set_rendered(true) }
        // Removing it puts the bones back (RagdollSystem).
        state.ragdoll.remove_subtree()
        player.head_target().trs(state.standing_local)
        hold_root(player, false)
        if player.gamepad { player.gamepad.enable() }
        if state.controls && state.controls["desktop"] { state.controls.desktop.enable() }
        player.avatar().set_paused(false)
        return true
    }
    for saved in state.bones { saved[0].trs(saved[1]) }
    player.lay.frame.trs({ translation = [0.0, 0.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
    let xr = player.xr_input()
    if xr { xr.unlock_head() } else { player.head_target().world_trs(state.standing) }
    if state.marker { state.marker.remove_subtree() }
    if player.gamepad { player.gamepad.enable() }
    if state.controls && state.controls["desktop"] { state.controls.desktop.enable() }
    player.avatar().set_paused(false)
    return true
}

export fn is_down(player) { return player["downed"] != null }

// on_death / on_respawn for a local player: leave any seat, lie down
// (alternating on the back and on the side), and get back up. controls() is
// called at death for lie_down's controls, e.g. the desktop locomotion.
export fn player_down_hooks(player, controls) {
    return down_hooks(player, controls, false)
}

export fn player_ragdoll_hooks(player, controls) {
    return down_hooks(player, controls, true)
}

fn down_hooks(player, controls, use_ragdoll) {
    // view_was: the camera view before a ragdoll death switched to third
    // person (null when it didn't).
    let fall = { count = 0 view_was = null }
    fn down() {
        player.set_riding_enabled(false)
        let kind = "back"
        if fall.count % 2 == 1 { kind = "side" }
        fall.count = fall.count + 1
        let held = null
        if controls { held = controls() }
        if use_ragdoll && ragdoll_down_with_controls(player, kind, held, false, null) {
            // Watch your own body fall: third person until you get up.
            if player["camera_view"] {
                fall.view_was = player.camera_view.enabled()
                player.camera_view.set(true)
            }
            return
        }
        lie_down(player, kind, held)
    }
    fn up() {
        get_up(player)
        player.set_riding_enabled(true)
        if fall.view_was != null {
            player.camera_view.set(fall.view_was)
            fall.view_was = null
        }
    }
    return { down = down up = up }
}

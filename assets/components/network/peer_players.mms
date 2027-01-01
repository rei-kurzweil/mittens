import { f32, str, vec3, vec4 } from "types"
import { make_rooftop_player } from "../characters/rooftop_player.mms"
import { controller_hand_curls } from "./controller_hand_curls.mms"
import { vroid_facial_emotes } from "../animations/facial_emotes.mms"
import { peer_ragdoll } from "./peer_ragdoll.mms"
import { peer_rides } from "./peer_rides.mms"

// Two-player sessions: the local player sent to the peer and the peer's
// player built here, over typed UDP channels (the scheme Minimal Town uses).
// Each machine solves its own rigs; what travels is the root, head and hand
// transforms, hand validity, blinks, finger curls, and events for the avatar
// choice, desired height, flight and the facial emote (the XR emote wheel's
// "XrEmote_<id>" DataEvents; played on the peer's model by preset id, not
// per-frame morph weights). The mouth travels as values sent only while
// they change: the voice-driven visemes (VISEMES) and the emote's mouth
// share, so the peer sees the same emote/voice mix and a still mouth costs
// nothing.
//
// The head and hands arrive at 20 Hz with their speed and are smoothed by a
// MotionBlend each. A player who dies as a ragdoll falls as one here too
// (peer_ragdoll); their poses pause until they get up.
//
// Aboard a truck or a train, the root is sent relative to it (with
// blend_root), so the peer sees the rider in place on their own copy of the
// vehicle rather than where the vehicle was when the pose was sent. The pose
// carries only the ride's number; peer_rides says which vehicle and seat that
// is, and sits the peer's avatar in it.
//
// The peer's player is built when they join and removed when they leave.
// Scene state that also travels (a train, pickups, ...) connects through the
// hooks, on the same channel group and address.
//
// options:
//   net (MultiplayerSession), socket (the session's UdpSocket), remote_port
//   (the peer's channel port), local (make_rooftop_player's local player),
//   use_xr, use_desktop, remote_avatar (the peer's first avatar, "mitten"),
//   remote_spawn ([x, y, z]); the peer's player shows a health bar over its
//   head, turned to the local player's view; on_connect(group, address) and on_disconnect()
//   (optional), on_status(text) (optional), on_remote(remote) and
//   on_remote_removed() (optional: the peer's player was built, or is about
//   to be removed), remote_shield_mount (optional: build the peer's player
//   with a shield mount, for worn shields), blend_root (optional: send the
//   root with its motion on "root.motion" and smooth the peer's root with a
//   MotionBlend between updates, docs/task/multiplayer-motion-blending.md;
//   both players need it), voice (optional: play the peer's voice chat,
//   AudioStream.voice(peer_id), from their player's head height; the scene
//   also needs a VoiceChat for the session).
// Returns { root (attach it), tick(dt) (call every frame), remote() (the
// peer's player or null), connected(), set_root_blending(on) (with
// blend_root: off shows each update as it arrives, for comparing) }.
type PeerPlayersOptions = {
    net: any
    socket: any
    remote_port: f32
    local: any
    use_xr: bool
    use_desktop: bool
    remote_avatar?: str   // default "mitten"
    remote_spawn?: vec3
    on_connect?: any
    on_disconnect?: any
    on_status?: any
    on_remote?: any
    on_remote_removed?: any
    remote_shield_mount?: bool   // default false
    blend_root?: bool   // default false
    voice?: bool   // default false
}
let SEND_SECONDS = 0.05
let AVATAR_RETRY_SECONDS = 2.0
let AVATAR_RETRY_LIMIT = 3
// Mouth morphs driven locally (AVC's microphone level today; webcam mouth
// tracking later adds its visemes here), each on its own "mouth.<name>" channel.
let VISEMES = ["viseme_aa"]
// A changing value goes out once it moves past CHANGE_EPSILON (at the 20 Hz
// send rate); once it settles, its final value SETTLE_REPEATS more times (a
// lost packet can't leave the mouth half open); then nothing until it moves.
let CHANGE_EPSILON = 0.02
let SETTLE_REPEATS = 3

fn changing_value(name: str) -> any {
    return { name = name link = null sent = -1.0 settle = 0 }
}
fn send_changing(value_state: any, value: f32) {
    let link = value_state.link
    if !link || !link.ready() { return }
    if Math.abs(value - value_state.sent) > CHANGE_EPSILON {
        value_state.settle = SETTLE_REPEATS
    } else if value_state.settle > 0 {
        value_state.settle = value_state.settle - 1
    } else {
        return
    }
    link.write(value)
    value_state.sent = value
}

export fn peer_players(options: PeerPlayersOptions) -> any {
    let net = options.net
    let socket = options.socket
    let local = options.local
    let use_xr = options.use_xr
    let use_desktop = options.use_desktop
    let remote_avatar = "mitten"
    if options["remote_avatar"] != null { remote_avatar = options.remote_avatar }
    let pose_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3 }
    // A head or hand in its root's space, with its speed there.
    let limb_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3, linear: vec3 }
    // The root with its motion, measured by a MotionProbe on the sender, both
    // relative to the vehicle of the ride it's on (peer_rides; 0 for the world).
    let motion_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3,
        linear: vec3, acceleration: vec3, angular: vec3, ride: f32 }
    let blend_root = options["blend_root"] == true
    let blending = { on = true probe = null }
    if blend_root {
        blending.probe = MotionProbe.space("carrier") { name = "peer_players_root_probe" }
        local.root.attach(blending.probe)
    }
    fn status(text: str) { if options["on_status"] { options.on_status(text) } }

    let remote_scene = T { name = "peer_players_remote" }
    let channel_groups = T { name = "peer_players_channels" }
    let root = T { name = "peer_players" remote_scene channel_groups }
    let peer = { player = null }
    // The peer's smoothed poses. snap: the next one is shown at once (the
    // first, or the first after a pause).
    let shown = {
        root = { blend = null snap = true }
        head = { blend = null snap = true }
        left = { blend = null snap = true }
        right = { blend = null snap = true }
    }
    // The local poses sent last, for their speed.
    let sent_limbs = { head = null left = null right = null }
    fn pause_poses() {
        for part in ["root", "head", "left", "right"] {
            let track = shown[part]
            track.snap = true
            if track.blend { track.blend.set_enabled(false) }
        }
    }
    let ragdolls = peer_ragdoll({ socket = socket local = local root = root
        remote = fn() -> any { return peer.player } on_down = pause_poses })
    let rides = peer_rides({ socket = socket remote = fn() -> any { return peer.player } })
    let links = {
        root = null head = null left = null right = null blink_left = null blink_right = null
        left_valid = null right_valid = null avatar = null height = null flight = null head_mode = null emote = null
    }
    let send = {
        ticks = 0.0 elapsed = 0.0 sent_avatar = null avatar_repeats = 0 sent_height = -1.0 height_repeats = 0
        sent_flight = null flight_repeats = 0 flight_elapsed = 0.0
        emote = "none" sent_emote = null emote_repeats = 0 emote_elapsed = 0.0
        visemes = [] emote_mouth = changing_value("avatar.emote.mouth")
    }
    for viseme in VISEMES { send.visemes.push(changing_value("mouth." + viseme)) }
    let connection = {
        root = null avatar_group = null address = null peer_avatar = null voice = null
        avatar_retry = null avatar_retry_elapsed = 0.0 avatar_retries = 0
        peer_emote = "none" peer_emote_mouth = 0.0 emote_model = null emote_applied = null
    }
    let emote_presets = vroid_facial_emotes()
    fn emote_preset(id: str) -> any {
        for preset in emote_presets { if preset.id == id { return preset } }
        return null
    }
    // The local wheel's emote, as it announces it.
    on_global("DataEvent", fn(event) {
        if event == "XrEmote_none" { send.emote = "none" return }
        for preset in emote_presets {
            if event == "XrEmote_" + preset.id { send.emote = preset.id return }
        }
    })
    // The peer's emote on a model with the VRoid targets, split as
    // the wheel's mixer does: brows and eyes full, the emote's mouth at the
    // share it sends (their voice opens the mouth through the visemes).
    fn play_peer_emote() {
        let model = connection.emote_model
        if !model { return }
        let preset = emote_preset(connection.peer_emote)
        let applied = connection.emote_applied
        if applied != null && (preset == null || applied.id != preset.id) {
            for target in applied.upper { model.set_morph_weight(target, null) }
            model.set_morph_weight(applied.mouth, null)
        }
        connection.emote_applied = preset
        if preset == null { return }
        for target in preset.upper { model.set_morph_weight(target, 1.0) }
        model.set_morph_weight(preset.mouth, connection.peer_emote_mouth)
    }
    // A local morph's weight (0 on Miku, or a target the model lacks).
    fn local_morph(label: str) -> f32 {
        if local.avatar_id() == "flandre" && label != "viseme_aa" { return 0.0 }
        let weight = local.blink(label)
        if weight == null { return 0.0 }
        return weight
    }
    let xr_gamepad = query("#local_xr_locomotion")
    let hand_curls = controller_hand_curls({
        socket = socket xr = use_xr input = xr_gamepad
        left_driver = local.left_driver right_driver = local.right_driver
    })

    fn publish(name: str, address: str, kind: any) -> any {
        let channel = socket.publish(name).to(address).type(kind)
        connection.root.attach(channel)
        return channel
    }
    fn show_pose(track: any, pose: any) {
        if !track.blend || !ragdolls.showing() { return }
        if track.snap {
            track.snap = false
            track.blend.set_enabled(true)
            track.blend.snap_to(pose)
            return
        }
        if blending.on { track.blend.correct(pose) } else { track.blend.snap_to(pose) }
    }
    fn receive_pose(group: any, name: str, address: str, kind: any, track: any) {
        let channel = socket.subscribe(name).from(address).type(kind)
        group.attach(channel)
        on(channel, "UdpSample", fn(sample) { show_pose(track, sample.value) })
    }
    // A hand that comes back starts where it is, not from where it last was.
    fn show_valid(driver: any, track: any, valid: bool) {
        driver.set_pose_valid(valid)
        if !valid { track.snap = true }
    }
    // The blend is the limb's only writer from the first pose on.
    fn blend_limb(track: any, limb: any, label: str) {
        if track.blend && track.blend.is_alive() { track.blend.remove_subtree() }
        let blend = MotionBlend.over(0.075).snap(1.0).settle(0.15).space("local").enabled(false) { name = label }
        limb.attach(blend)
        track.blend = blend
        track.snap = true
    }
    fn bind_peer_avatar(head: any, model: any, choice: str) {
        if !connection.root { return }
        hand_curls.bind_model(model, choice)
        if connection.avatar_group { connection.avatar_group.remove_subtree() }
        let group = T { name = "peer_avatar_channels" }
        connection.root.attach(group)
        connection.avatar_group = group
        let address = connection.address
        // The head target is new with each avatar.
        blend_limb(shown.head, head, "remote_head_blend")
        ragdolls.body_changed()
        receive_pose(group, "head", address, limb_type, shown.head)
        connection.emote_model = null
        connection.emote_applied = null
        if choice != "miku" {
            if choice != "flandre" {
                connection.emote_model = model
                play_peer_emote()
            }
            for viseme in VISEMES {
                let mouth = socket.subscribe("mouth." + viseme).from(address).type(f32)
                group.attach(mouth.bind_morph(model, viseme))
            }
            let blink_left = socket.subscribe("blink.left").from(address).type(f32)
            group.attach(blink_left.bind_morph(model, "left_eye_blink"))
            let blink_right = socket.subscribe("blink.right").from(address).type(f32)
            group.attach(blink_right.bind_morph(model, "right_eye_blink"))
        }
    }
    fn make_remote() -> any {
        if peer.player { return peer.player }
        let remote = make_rooftop_player({
            prefix = "remote" local_player = false avatar = remote_avatar use_xr = use_xr use_desktop = use_desktop
            opaque_bucket = "near" show_health = true health_view = options.local.health_view
            shield_mount = options["remote_shield_mount"] == true
            // Its hands arrive as the peer's GripAim poses.
            peer_hands = true
        })
        if options["remote_spawn"] != null { remote.root.update_transform(options.remote_spawn) }
        if blend_root {
            // The blend is the root's only writer from here on.
            let blend = MotionBlend.over(0.075).snap(2.0).settle(0.15) { name = "remote_root_blend" }
            remote.root.attach(blend)
            shown.root.blend = blend
            shown.root.snap = true
        }
        blend_limb(shown.left, remote.left, "remote_left_hand_blend")
        blend_limb(shown.right, remote.right, "remote_right_hand_blend")
        remote.on_avatar_changed(bind_peer_avatar)
        remote_scene.attach(remote.root)
        peer.player = remote
        if options["on_remote"] { options.on_remote(remote) }
        return remote
    }
    fn remove_remote() {
        let remote = peer.player
        if !remote { return }
        peer.player = null
        for part in ["root", "head", "left", "right"] { shown[part].blend = null }
        if options["on_remote_removed"] { options.on_remote_removed() }
        remote.dispose()
        remote.root.remove_subtree()
    }

    // Avatar choices are events: each peer sends its choice when the other
    // joins and when it switches. A failed or timed-out load keeps the current
    // remote avatar and retries the same choice locally.
    fn receive_avatar_status(message: str, success: bool) {
        if success != false || connection.avatar_retries >= AVATAR_RETRY_LIMIT { return }
        connection.avatar_retries = connection.avatar_retries + 1
        connection.avatar_retry = connection.peer_avatar
        connection.avatar_retry_elapsed = 0.0
    }
    fn disconnect() {
        hand_curls.disconnect()
        ragdolls.disconnect()
        rides.disconnect()
        if options["on_disconnect"] { options.on_disconnect() }
        connection.avatar_retry = null
        if connection.root { connection.root.remove_subtree() connection.root = null }
        links.root = null
        links.avatar = null
        links.height = null
        links.flight = null
        links.head_mode = null
        links.emote = null
        for value in send.visemes { value.link = null }
        send.emote_mouth.link = null
        connection.peer_emote = "none"
        connection.peer_emote_mouth = 0.0
        connection.emote_model = null
        connection.emote_applied = null
    }

    on(net, "MultiplayerConnected", fn(event) { status("connected; waiting for the other player") })
    on(net, "MultiplayerPeerJoined", fn(event) {
        let ip = net.peer_ip(event.peer_id)
        if !ip { return }
        let remote = make_remote()
        remote.label.set_text(event.name)
        if connection.root { disconnect() }
        if options["voice"] == true {
            // Heard from about head height on their root (the head target
            // is rebuilt on avatar changes; the root isn't).
            if connection.voice { connection.voice.remove_subtree() }
            connection.voice = T.position(0.0, 1.5, 0.0) {
                name = "peer_players_voice"
                AudioOutput.range(1.0, 25.0) { AudioStream.voice(event.peer_id) }
            }
            remote.root.attach(connection.voice)
        }
        let group = T { name = "peer_channels" }
        channel_groups.attach(group)
        connection.root = group
        let address = ip + ":" + options.remote_port
        connection.address = address
        connection.avatar_group = null
        connection.peer_avatar = null
        connection.avatar_retry = null
        connection.avatar_retries = 0
        send.sent_avatar = null
        send.sent_height = -1.0
        send.sent_flight = null
        send.flight_elapsed = 0.0
        send.sent_emote = null
        connection.peer_emote = "none"
        connection.peer_emote_mouth = 0.0
        hand_curls.connect(group, address)
        if blend_root {
            links.root = publish("root.motion", address, motion_type)
        } else {
            links.root = publish("root", address, pose_type)
        }
        links.head = publish("head", address, limb_type)
        links.left = publish("left-hand", address, limb_type)
        links.right = publish("right-hand", address, limb_type)
        links.blink_left = publish("blink.left", address, f32)
        links.blink_right = publish("blink.right", address, f32)
        links.left_valid = publish("left-hand.valid", address, f32)
        links.right_valid = publish("right-hand.valid", address, f32)
        links.avatar = publish("avatar", address, str)
        links.height = publish("avatar.height", address, f32)
        let height_channel = socket.subscribe("avatar.height").from(address).type(f32)
        group.attach(height_channel)
        on(height_channel, "UdpSample", fn(sample) {
            // Zero means the model's default height.
            let height = null
            if sample.value > 0.0 { height = sample.value }
            remote.set_remote_height(height, receive_avatar_status)
        })
        links.flight = publish("avatar.flight", address, f32)
        let flight_channel = socket.subscribe("avatar.flight").from(address).type(f32)
        group.attach(flight_channel)
        on(flight_channel, "UdpSample", fn(sample) { remote.set_remote_flying(sample.value > 0.5) })
        // The sender's head position is either a desktop pivot or a tracked
        // eye pose. The receiver's own view mode says nothing about it.
        links.head_mode = publish("avatar.desktop_head", address, f32)
        let head_mode = socket.subscribe("avatar.desktop_head").from(address).type(f32)
        group.attach(head_mode)
        on(head_mode, "UdpSample", fn(sample) { remote.set_remote_desktop_head(sample.value > 0.5) })
        links.emote = publish("avatar.emote", address, str)
        let emote_channel = socket.subscribe("avatar.emote").from(address).type(str)
        group.attach(emote_channel)
        on(emote_channel, "UdpSample", fn(sample) {
            // Repeats and the once-a-second resend arrive too; apply changes only.
            if sample.value == connection.peer_emote { return }
            connection.peer_emote = sample.value
            play_peer_emote()
        })
        // Changing values start unsent, so the current ones go out once on join.
        for value in send.visemes {
            value.link = publish(value.name, address, f32)
            value.sent = -1.0
            value.settle = 0
        }
        send.emote_mouth.link = publish(send.emote_mouth.name, address, f32)
        send.emote_mouth.sent = -1.0
        send.emote_mouth.settle = 0
        let emote_mouth = socket.subscribe("avatar.emote.mouth").from(address).type(f32)
        group.attach(emote_mouth)
        on(emote_mouth, "UdpSample", fn(sample) {
            connection.peer_emote_mouth = sample.value
            let applied = connection.emote_applied
            if connection.emote_model && applied != null {
                connection.emote_model.set_morph_weight(applied.mouth, sample.value)
            }
        })
        let avatar_channel = socket.subscribe("avatar").from(address).type(str)
        group.attach(avatar_channel)
        on(avatar_channel, "UdpSample", fn(sample) {
            // Each choice arrives as a short burst; apply it once.
            if sample.value == connection.peer_avatar { return }
            connection.peer_avatar = sample.value
            connection.avatar_retry = null
            connection.avatar_retries = 0
            remote.select_avatar(sample.value, receive_avatar_status)
        })
        if blend_root {
            rides.connect(group, address)
            let root_motion = socket.subscribe("root.motion").from(address).type(motion_type)
            group.attach(root_motion)
            on(root_motion, "UdpSample", fn(sample) {
                let pose = sample.value
                let vehicle = rides.vehicle(pose.ride)
                // Its announcement is still on the way: hold the last pose.
                if vehicle == null { return }
                show_pose(shown.root, {
                    translation = pose.translation rotation_quat_xyzw = pose.rotation_quat_xyzw
                    linear = pose.linear acceleration = pose.acceleration angular = pose.angular carrier = vehicle
                })
                rides.sit()
            })
        } else {
            let root_channel = socket.subscribe("root").from(address).type(pose_type)
            group.attach(root_channel)
            on(root_channel, "UdpSample", fn(sample) {
                if ragdolls.showing() { remote.root.world_trs(sample.value) }
            })
        }
        receive_pose(group, "left-hand", address, limb_type, shown.left)
        receive_pose(group, "right-hand", address, limb_type, shown.right)
        let left_valid = socket.subscribe("left-hand.valid").from(address).type(f32)
        group.attach(left_valid)
        on(left_valid, "UdpSample", fn(sample) { show_valid(remote.left_driver, shown.left, sample.value > 0.5) })
        let right_valid = socket.subscribe("right-hand.valid").from(address).type(f32)
        group.attach(right_valid)
        on(right_valid, "UdpSample", fn(sample) { show_valid(remote.right_driver, shown.right, sample.value > 0.5) })
        remote.bind_avatar()
        ragdolls.connect(group, address)
        if options["on_connect"] { options.on_connect(group, address) }
        status(event.name + " joined")
    })
    on(net, "MultiplayerPeerLeft", fn(event) {
        // Goes with the remote's subtree.
        connection.voice = null
        disconnect()
        remove_remote()
        status(event.name + " left")
    })
    on(net, "MultiplayerError", fn(event) { status("session " + event.phase + ": " + event.message) })

    fn send_events() {
        // A switch (or a join, which clears sent_avatar) starts a short burst
        // so one lost packet cannot drop the event.
        let choice = local.avatar_id()
        if choice != send.sent_avatar {
            send.sent_avatar = choice
            send.avatar_repeats = 4
        }
        let height = local.desired_height()
        if height != send.sent_height {
            send.sent_height = height
            send.height_repeats = 4
        }
        if send.height_repeats > 0 && links.height && links.height.ready() {
            let sample = 0.0
            if height != null { sample = height }
            links.height.write(sample)
            send.height_repeats = send.height_repeats - 1
        }
        if send.avatar_repeats > 0 && links.avatar && links.avatar.ready() {
            links.avatar.write(choice)
            send.avatar_repeats = send.avatar_repeats - 1
        }
        if links.flight {
            let flying = local.flying()
            if flying != send.sent_flight {
                send.sent_flight = flying
                send.flight_repeats = 4
            }
            if links.flight.ready() && (send.flight_repeats > 0 || send.flight_elapsed >= 1.0) {
                let sample = 0.0
                if flying { sample = 1.0 }
                links.flight.write(sample)
                if links.head_mode && links.head_mode.ready() {
                    let desktop = 0.0
                    if use_desktop && !use_xr { desktop = 1.0 }
                    links.head_mode.write(desktop)
                }
                send.flight_elapsed = 0.0
                if send.flight_repeats > 0 { send.flight_repeats = send.flight_repeats - 1 }
            }
        }
    }
    fn send_emote() {
        if !links.emote { return }
        // A change goes out as a short burst; the current one again once a
        // second, so a late or lossy peer still converges.
        if send.emote != send.sent_emote {
            send.sent_emote = send.emote
            send.emote_repeats = 4
        }
        if links.emote.ready() && (send.emote_repeats > 0 || send.emote_elapsed >= 1.0) {
            links.emote.write(send.emote)
            send.emote_elapsed = 0.0
            if send.emote_repeats > 0 { send.emote_repeats = send.emote_repeats - 1 }
        }
        // The emote's mouth share: the split mouth target, or the whole-face
        // one on avatars without a voice-driven mouth.
        let mouth = 0.0
        let preset = emote_preset(send.emote)
        if preset != null { mouth = Math.max(local_morph(preset.mouth), local_morph(preset.target)) }
        send_changing(send.emote_mouth, mouth)
        for i in range(len(VISEMES)) { send_changing(send.visemes[i], local_morph(VISEMES[i])) }
    }
    // A limb's pose with its mean speed since the last send, dt seconds ago.
    fn send_limb(part: str, pose: any, dt: f32) {
        let before = sent_limbs[part]
        sent_limbs[part] = pose
        if pose == null || !links[part].ready() { return }
        let linear = [0.0, 0.0, 0.0]
        if before != null && dt > 0.001 {
            let a = before.translation
            let b = pose.translation
            linear = [(b[0] - a[0]) / dt, (b[1] - a[1]) / dt, (b[2] - a[2]) / dt]
        }
        links[part].write({ translation = pose.translation rotation_quat_xyzw = pose.rotation_quat_xyzw
            scale = pose.scale linear = linear })
    }
    // A tracked hand, or a desktop one reaching or holding, goes out as the
    // same pose. A hand at rest (null) sends only that it's invalid: the peer
    // keeps its last pose to ease the arm down from.
    fn send_hand(side: str, valid_link: any, dt: f32) {
        let pose = local.hand_pose(side)
        let valid = 0.0
        if pose != null { valid = 1.0 }
        send_limb(side, pose, dt)
        if valid_link.ready() { valid_link.write(valid) }
    }
    fn send_poses(dt: f32) {
        if !links.root || !links.root.ready() { return }
        if !ragdolls.sending() {
            for part in ["head", "left", "right"] { sent_limbs[part] = null }
            return
        }
        let world_pose = local.root.world_trs()
        if blend_root {
            let probe = blending.probe
            let pose = probe.pose()
            if pose != null {
                links.root.write({
                    translation = pose.translation rotation_quat_xyzw = pose.rotation_quat_xyzw scale = world_pose.scale
                    linear = probe.linear() acceleration = probe.acceleration() angular = probe.angular()
                    ride = rides.current(probe.carrier(), probe.seat(), probe.seat_lift(), probe.seat_forward())
                })
            }
        } else {
            links.root.write(world_pose)
        }
        send_limb("head", local.head_pose(), dt)
        if links.blink_left.ready() { links.blink_left.write(local.blink("left_eye_blink")) }
        if links.blink_right.ready() { links.blink_right.write(local.blink("right_eye_blink")) }
        send_hand("left", links.left_valid, dt)
        send_hand("right", links.right_valid, dt)
    }
    // Call every frame: retries, and the 20 Hz send.
    fn tick(dt: f32) {
        send.ticks = send.ticks + dt
        if connection.avatar_retry {
            connection.avatar_retry_elapsed = connection.avatar_retry_elapsed + dt
            if connection.avatar_retry_elapsed >= AVATAR_RETRY_SECONDS {
                let retry_choice = connection.avatar_retry
                connection.avatar_retry = null
                if peer.player { peer.player.select_avatar(retry_choice, receive_avatar_status) }
            }
        }
        send.elapsed = send.elapsed + dt
        if send.elapsed < SEND_SECONDS { return }
        hand_curls.tick(send.elapsed)
        send.flight_elapsed = send.flight_elapsed + send.elapsed
        send.emote_elapsed = send.emote_elapsed + send.elapsed
        let since_send = send.elapsed
        send.elapsed = 0.0
        // Before the poses: they stop as the local player goes down.
        ragdolls.beat()
        send_events()
        send_emote()
        send_poses(since_send)
    }
    return {
        root = root
        tick = tick
        remote = fn() { return peer.player }
        connected = fn() { return connection.root != null }
        set_root_blending = fn(on) { blending.on = on }
    }
}

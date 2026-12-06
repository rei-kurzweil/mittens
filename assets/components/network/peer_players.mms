import { f32, str, vec3, vec4 } from "types"
import { make_rooftop_player } from "../characters/rooftop_player.mms"
import { controller_hand_curls } from "./controller_hand_curls.mms"
import { facial_emote_player, vroid_facial_emotes } from "../animations/facial_emotes.mms"

// Two-player sessions: the local player sent to the peer and the peer's
// player built here, over typed UDP channels (the scheme Minimal Town uses).
// Each machine solves its own rigs; what travels is the root, head and hand
// transforms, hand validity, blinks, finger curls, and events for the avatar
// choice, desired height, flight and the facial emote (the XR emote wheel's
// "XrEmote_<id>" DataEvents; played on the peer's model by preset id, not
// per-frame morph weights).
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
//   with a shield mount, for worn shields).
// Returns { root (attach it), tick(dt) (call every frame), remote() (the
// peer's player or null), connected() }.
let SEND_SECONDS = 0.05
let AVATAR_RETRY_SECONDS = 2.0
let AVATAR_RETRY_LIMIT = 3

export fn peer_players(options) {
    let net = options.net
    let socket = options.socket
    let local = options.local
    let use_xr = options.use_xr
    let use_desktop = options.use_desktop
    let remote_avatar = "mitten"
    if options["remote_avatar"] != null { remote_avatar = options.remote_avatar }
    let pose_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3 }
    fn status(text) { if options["on_status"] { options.on_status(text) } }

    let remote_scene = T { name = "peer_players_remote" }
    let channel_groups = T { name = "peer_players_channels" }
    let root = T { name = "peer_players" remote_scene channel_groups }
    let peer = { player = null }
    let links = {
        root = null head = null left = null right = null blink_left = null blink_right = null
        left_valid = null right_valid = null avatar = null height = null flight = null emote = null
    }
    let send = {
        ticks = 0.0 elapsed = 0.0 sent_avatar = null avatar_repeats = 0 sent_height = -1.0 height_repeats = 0
        sent_flight = null flight_repeats = 0 flight_elapsed = 0.0
        emote = "none" sent_emote = null emote_repeats = 0 emote_elapsed = 0.0
    }
    let connection = {
        root = null avatar_group = null address = null peer_avatar = null
        avatar_retry = null avatar_retry_elapsed = 0.0 avatar_retries = 0
        peer_emote = "none" emote_player = null
    }
    let emote_presets = vroid_facial_emotes()
    fn emote_preset(id) {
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
    // The peer's emote on their model (VRoid targets; not on Miku).
    fn play_peer_emote() {
        if connection.emote_player { connection.emote_player(emote_preset(connection.peer_emote)) }
    }
    let xr_gamepad = query("#local_xr_locomotion")
    let hand_curls = controller_hand_curls({
        socket = socket xr = use_xr input = xr_gamepad
        left_driver = local.left_driver right_driver = local.right_driver
    })

    fn publish(name, address, kind) {
        let channel = socket.publish(name).to(address).type(kind)
        connection.root.attach(channel)
        return channel
    }
    fn receive_transform(group, name, address, target, space) {
        let channel = socket.subscribe(name).from(address).type(pose_type)
        let configured = channel.bind_transform(target, { space = space })
        group.attach(configured)
    }
    fn bind_peer_avatar(head, model, choice) {
        if !connection.root { return }
        hand_curls.bind_model(model, choice)
        if connection.avatar_group { connection.avatar_group.remove_subtree() }
        let group = T { name = "peer_avatar_channels" }
        connection.root.attach(group)
        connection.avatar_group = group
        let address = connection.address
        receive_transform(group, "head", address, head, "local")
        connection.emote_player = null
        if choice != "miku" {
            connection.emote_player = facial_emote_player(model)
            play_peer_emote()
            let blink_left = socket.subscribe("blink.left").from(address).type(f32)
            group.attach(blink_left.bind_morph(model, "left_eye_blink"))
            let blink_right = socket.subscribe("blink.right").from(address).type(f32)
            group.attach(blink_right.bind_morph(model, "right_eye_blink"))
        }
    }
    fn make_remote() {
        if peer.player { return peer.player }
        let remote = make_rooftop_player({
            prefix = "remote" local_player = false avatar = remote_avatar use_xr = use_xr use_desktop = use_desktop
            opaque_bucket = "near" show_health = true health_view = options.local.health_view
            shield_mount = options["remote_shield_mount"] == true
        })
        if options["remote_spawn"] != null { remote.root.update_transform(options.remote_spawn) }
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
        if options["on_remote_removed"] { options.on_remote_removed() }
        remote.dispose()
        remote.root.remove_subtree()
    }

    // Avatar choices are events: each peer sends its choice when the other
    // joins and when it switches. A failed or timed-out load keeps the current
    // remote avatar and retries the same choice locally.
    fn receive_avatar_status(message, success) {
        if success != false || connection.avatar_retries >= AVATAR_RETRY_LIMIT { return }
        connection.avatar_retries = connection.avatar_retries + 1
        connection.avatar_retry = connection.peer_avatar
        connection.avatar_retry_elapsed = 0.0
    }
    fn disconnect() {
        hand_curls.disconnect()
        if options["on_disconnect"] { options.on_disconnect() }
        connection.avatar_retry = null
        if connection.root { connection.root.remove_subtree() connection.root = null }
        links.root = null
        links.avatar = null
        links.height = null
        links.flight = null
        links.emote = null
        connection.peer_emote = "none"
        connection.emote_player = null
    }

    on(net, "MultiplayerConnected", fn(event) { status("connected; waiting for the other player") })
    on(net, "MultiplayerPeerJoined", fn(event) {
        let ip = net.peer_ip(event.peer_id)
        if !ip { return }
        let remote = make_remote()
        remote.label.set_text(event.name)
        if connection.root { disconnect() }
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
        send.sent_emote = null
        connection.peer_emote = "none"
        hand_curls.connect(group, address)
        links.root = publish("root", address, pose_type)
        links.head = publish("head", address, pose_type)
        links.left = publish("left-hand", address, pose_type)
        links.right = publish("right-hand", address, pose_type)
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
        links.emote = publish("avatar.emote", address, str)
        let emote_channel = socket.subscribe("avatar.emote").from(address).type(str)
        group.attach(emote_channel)
        on(emote_channel, "UdpSample", fn(sample) {
            // Repeats and the once-a-second resend arrive too; apply changes only.
            if sample.value == connection.peer_emote { return }
            connection.peer_emote = sample.value
            play_peer_emote()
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
        receive_transform(group, "root", address, remote.root, "world")
        receive_transform(group, "left-hand", address, remote.left, "local")
        receive_transform(group, "right-hand", address, remote.right, "local")
        let left_valid = socket.subscribe("left-hand.valid").from(address).type(f32)
        group.attach(left_valid)
        on(left_valid, "UdpSample", fn(sample) { remote.left_driver.set_pose_valid(sample.value > 0.5) })
        let right_valid = socket.subscribe("right-hand.valid").from(address).type(f32)
        group.attach(right_valid)
        on(right_valid, "UdpSample", fn(sample) { remote.right_driver.set_pose_valid(sample.value > 0.5) })
        remote.bind_avatar()
        if options["on_connect"] { options.on_connect(group, address) }
        status(event.name + " joined")
    })
    on(net, "MultiplayerPeerLeft", fn(event) {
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
    }
    fn send_poses() {
        if !links.root || !links.root.ready() { return }
        links.root.write(local.root.world_trs())
        if links.head.ready() { links.head.write(local.head_pose()) }
        if links.left.ready() { links.left.write(local.left.trs()) }
        if links.right.ready() { links.right.write(local.right.trs()) }
        if links.blink_left.ready() { links.blink_left.write(local.blink("left_eye_blink")) }
        if links.blink_right.ready() { links.blink_right.write(local.blink("right_eye_blink")) }
        let left_tracked = 0.0
        let right_tracked = 0.0
        if local.left_driver.pose_valid() { left_tracked = 1.0 }
        if local.right_driver.pose_valid() { right_tracked = 1.0 }
        if links.left_valid.ready() { links.left_valid.write(left_tracked) }
        if links.right_valid.ready() { links.right_valid.write(right_tracked) }
    }
    // Call every frame: retries, and the 20 Hz send.
    fn tick(dt) {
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
        send.elapsed = 0.0
        send_events()
        send_emote()
        send_poses()
    }
    return {
        root = root
        tick = tick
        remote = fn() { return peer.player }
        connected = fn() { return connection.root != null }
    }
}

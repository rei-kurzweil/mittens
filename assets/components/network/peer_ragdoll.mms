import { f32, str, vec3, vec4 } from "types"
import { get_up, is_ragdoll, ragdoll_follow, ragdoll_start } from "../characters/downed.mms"
import { ragdoll_sync } from "./ragdoll_sync.mms"

// The two players' deaths, for peer_players. When a player goes down as a
// ragdoll (downed.mms), the peer's copy of them falls too, from the same place
// with the same start; ragdoll_sync keeps the bodies together until they get
// up. Going down and getting up are events, repeated a few times and then once
// a second, on "avatar.down".
//
// While a body is down its root, head and hands aren't sent (sending() is
// false) and the peer's copy must be left to its ragdoll (showing() is false).

let EVENT_REPEATS = 4
let BEATS_PER_SECOND = 20
// A copy standing further than this from where the player went down (one who
// joined after that) is put there first.
let PLACE_WITHIN = 1.0

let down_type = {
    // life counts the player's deaths; down is 1 until they get up again.
    life: f32, down: f32, velocity: vec3, push: vec3,
    root_pos: vec3, root_rot: vec4, head_pos: vec3, head_rot: vec4,
}

type PeerRagdollOptions = {
    socket: any
    local: any
    // Holds the pull targets; a transform that isn't moved.
    root: any
    // The peer's player (or null), and what to do as it goes down.
    remote: any
    on_down: any
}

fn far_apart(a: vec3, b: vec3) -> bool {
    let x = a[0] - b[0]
    let y = a[1] - b[1]
    let z = a[2] - b[2]
    return x * x + y * y + z * z > PLACE_WITHIN * PLACE_WITHIN
}

// { connect(group, address), disconnect(), beat() (20 Hz), sending(),
// showing(), body_changed() (the peer's copy got a new avatar) }.
export fn peer_ragdoll(options: PeerRagdollOptions) -> any {
    let local = options.local
    let state = {
        generation = 0 outgoing = null beats = 0 repeats = 0
        // The local player's last event.
        event = null
        // The peer's: which death, whether they're down, how it began, and
        // whether their copy has fallen.
        life = 0.0 down = false start = null fallen = false
    }
    fn local_life() -> f32 {
        if state.event { return state.event.life }
        return 0.0
    }
    let sent = ragdoll_sync({ socket = options.socket name = "avatar" owner = true root = options.root
        player = fn() -> any { return local } life = local_life })
    let received = ragdoll_sync({ socket = options.socket name = "avatar" owner = false root = options.root
        player = fn() -> any { return options.remote() } life = fn() -> f32 { return state.life } })

    fn watch_local() {
        let down = is_ragdoll(local)
        let was_down = state.event != null && state.event.down > 0.5
        if down == was_down { return }
        state.repeats = EVENT_REPEATS
        if !down {
            state.event.down = 0.0
            return
        }
        let start = ragdoll_start(local)
        let root = local.root.world_trs()
        let head = local.downed.standing_local
        state.event = { life = local_life() + 1.0 down = 1.0 velocity = start.velocity push = start.push
            root_pos = root.translation root_rot = root.rotation_quat_xyzw
            head_pos = head.translation head_rot = head.rotation_quat_xyzw }
    }

    fn stand_up() {
        let remote = options.remote()
        if state.fallen && remote { get_up(remote) }
        state.fallen = false
    }
    // Retried each beat until the copy's body has loaded and stands in place.
    fn fall() {
        let remote = options.remote()
        if !state.down || state.fallen || !remote { return }
        let start = state.start
        if far_apart(remote.root.world_trs().translation, start.root_pos) {
            let one = [1.0, 1.0, 1.0]
            remote.root.world_trs({ translation = start.root_pos rotation_quat_xyzw = start.root_rot scale = remote.root.trs().scale })
            remote.head_target().trs({ translation = start.head_pos rotation_quat_xyzw = start.head_rot scale = one })
            return
        }
        state.fallen = ragdoll_follow(remote, "back", { velocity = start.velocity push = start.push })
    }
    fn receive(value: any) {
        if value.life < state.life { return }
        let down = value.down > 0.5
        // Within one life they only get up.
        if value.life == state.life && (down || !state.down) { return }
        state.life = value.life
        stand_up()
        state.down = down
        state.start = value
        // The fall starts on the next beat, once an earlier one is put back.
        if down { options.on_down() }
    }

    fn beat() {
        watch_local()
        state.beats = state.beats + 1
        let second = state.beats >= BEATS_PER_SECOND
        if second {
            state.beats = 0
            received.beat()
        }
        fall()
        if !state.outgoing || !state.event { return }
        if (second || state.repeats > 0) && state.outgoing.ready() {
            state.outgoing.write(state.event)
            if state.repeats > 0 { state.repeats = state.repeats - 1 }
        }
        sent.beat()
    }
    fn disconnect() {
        state.generation = state.generation + 1
        state.outgoing = null
        sent.disconnect()
        received.disconnect()
        stand_up()
        state.life = 0.0
        state.down = false
        state.start = null
    }
    fn connect(group: any, address: str) {
        disconnect()
        let generation = state.generation
        state.outgoing = options.socket.publish("avatar.down").to(address).type(down_type)
        group.attach(state.outgoing)
        let incoming = options.socket.subscribe("avatar.down").from(address).type(down_type)
        group.attach(incoming)
        on(incoming, "UdpSample", fn(event) {
            if generation == state.generation { receive(event.value) }
        })
        sent.connect(group, address)
        received.connect(group, address)
        // Someone already down is announced to a peer who joins now.
        state.repeats = EVENT_REPEATS
    }
    // The old body took its ragdoll with it: the new one falls again.
    fn body_changed() {
        let remote = options.remote()
        if !state.fallen || !remote { return }
        remote.downed = null
        state.fallen = false
    }
    return { connect = connect disconnect = disconnect beat = beat body_changed = body_changed
        sending = fn() -> bool { return !is_ragdoll(local) }
        showing = fn() -> bool { return !state.down } }
}

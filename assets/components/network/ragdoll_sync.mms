import { f32, str, vec3 } from "types"

// Keeps a peer's copy of a ragdoll close to its owner's. Both simulate the
// fall themselves; this channel only corrects the copy, a little at a time:
//   <name>.ragdoll      owner -> peer, latest value, 10 Hz while the body
//                       moves; nothing once it rests and the peer has it
//   <name>.ragdoll.ack  peer -> owner: which rest it has settled into, or 0
//                       to ask for the body again
// A body that is picked up or blown about moves again, and so do the samples.
// Every sample has the torso (hips, both shoulders, head: enough to fix its
// place and which way it's turned) and two of the eight elbows, hands, knees
// and feet, taking turns, so the whole body goes out every 0.4 s and no
// sample is bigger than another. A part someone holds goes in every sample.
//
// The peer moves nothing itself: it has Ragdoll.grab pull each part that is
// too far off toward its reported place, as a hand would, so joints and floor
// still hold. That the body went down at all is the caller's to send
// (npc_replication's DOWN event).
//
// Works on anything shaped like a rooftop player that downed.mms has put
// down with a ragdoll, on both sides.
let TORSO = [["hips", "J_Bip_C_Hips"], ["head", "J_Bip_C_Head"],
    ["left_shoulder", "J_Bip_L_UpperArm"], ["right_shoulder", "J_Bip_R_UpperArm"]]
let LIMBS = [["left_hand", "J_Bip_L_Hand"], ["right_foot", "J_Bip_R_Foot"],
    ["right_hand", "J_Bip_R_Hand"], ["left_foot", "J_Bip_L_Foot"],
    ["left_elbow", "J_Bip_L_LowerArm"], ["right_knee", "J_Bip_R_LowerLeg"],
    ["right_elbow", "J_Bip_R_LowerArm"], ["left_knee", "J_Bip_L_LowerLeg"]]
// Body states on the wire.
let FALLING = 0.0
let HELD = 1.0
let RESTING = 2.0
let HIDDEN = 3.0
// In 20 Hz beats: a sample every MOVING_BEATS; at rest, REST_SAMPLES more
// (each limb twice), then one every RESTING_BEATS until the peer answers.
let MOVING_BEATS = 2
let RESTING_BEATS = 20
let REST_SAMPLES = 8
// Peer: samples left alone at the start of a fall. Both bodies got the same
// push, and a pulled part can't fall faster than Ragdoll drags one.
let FREE_SAMPLES = 7
// A part is pulled from PULL_FROM metres off until it's within PULL_UNTIL.
let PULL_FROM = 0.06
let PULL_UNTIL = 0.02
// Peer: a settled body this far from where it settled (a blast only felt
// here, say) asks the owner for its place again.
let LOST = 0.3

let ragdoll_sample = {
    // rest: counts the times a body came to rest (or was hidden).
    life: f32, state: f32, rest: f32, floor: f32,
    hips: vec3, head: vec3, left_shoulder: vec3, right_shoulder: vec3,
    limb_a: f32, limb_a_pos: vec3, limb_b: f32, limb_b_pos: vec3,
}

type RagdollSyncOptions = {
    socket: any
    name: str
    // The channel's prefix, and the owner's side of it.
    owner: bool
    // The body (a rooftop player) or null, and which of its lives this is.
    player: any
    life: any
    // Holds the pull targets; a transform that isn't moved.
    root: any
}

fn distance(a: vec3, b: vec3) -> f32 {
    let x = a[0] - b[0]
    let y = a[1] - b[1]
    let z = a[2] - b[2]
    return Math.sqrt(x * x + y * y + z * z)
}

// { connect(group, address), disconnect(), beat() (the owner calls it at 20 Hz,
// the peer once a second) }.
export fn ragdoll_sync(options: RagdollSyncOptions) -> any {
    let state = {
        generation = 0 outgoing = null ack = null beats = 0 next_limb = 0 rest_samples = 0
        // Owner: the last sample's body state, its rest and the one the peer has.
        code = FALLING rest = 0.0 acknowledged = 0.0
        // The downed state (downed.mms) the bones below belong to.
        fall = null bones = {} complete = false
        // Peer.
        anchors = {} pulled = {} samples = 0 samples_seen = 0 settled = false settled_at = null
    }

    // The fall in progress, or null. A new one starts over.
    fn current_fall() -> any {
        let player = options.player()
        if !player { return null }
        let fall = player["downed"]
        if !fall || !fall["ragdoll"] || !fall.ragdoll.is_alive() { return null }
        if fall != state.fall {
            state.fall = fall
            state.bones = {}
            state.complete = true
            for part in TORSO { find_bone(player, part) }
            for part in LIMBS { find_bone(player, part) }
            state.beats = 0
            state.code = FALLING
            state.rest_samples = 0
            state.samples = 0
            state.samples_seen = 0
            state.settled = false
            state.pulled = {}
        }
        if !state.complete { return null }
        return fall
    }
    fn find_bone(player: any, part: any) {
        let bone = player.root.query("[name='" + part[1] + "']")
        if bone { state.bones[part[0]] = bone } else { state.complete = false }
    }
    fn place(part: str) -> vec3 { return state.bones[part].world_trs().translation }

    // The limbs for the next sample: held ones first, then the next in turn.
    fn choose_limbs(fall: any) -> any {
        let chosen = []
        for i in range(len(LIMBS)) {
            for grip in fall.grips {
                if grip.held && grip.part == LIMBS[i][0] && len(chosen) < 2 { chosen.push(i) }
            }
        }
        for step in range(3) {
            let limb = state.next_limb
            let taken = len(chosen) >= 2 || (len(chosen) == 1 && chosen[0] == limb)
            if len(chosen) < 2 { state.next_limb = (state.next_limb + 1) % len(LIMBS) }
            if !taken { chosen.push(limb) }
        }
        return chosen
    }
    fn send(fall: any) {
        let ragdoll = fall.ragdoll
        let code = FALLING
        if ragdoll.grab_count() > 0 { code = HELD }
        else if fall.despawned { code = HIDDEN }
        else if ragdoll.frozen() { code = RESTING }
        if code != state.code {
            state.code = code
            state.rest_samples = 0
            state.beats = MOVING_BEATS
            if code >= RESTING { state.rest = state.rest + 1.0 }
        }
        if code >= RESTING && state.acknowledged == state.rest { return }
        state.beats = state.beats + 1
        let period = MOVING_BEATS
        if code >= RESTING && state.rest_samples >= REST_SAMPLES { period = RESTING_BEATS }
        if state.beats < period || !state.outgoing.ready() { return }
        state.beats = 0
        if code >= RESTING { state.rest_samples = state.rest_samples + 1 }
        let limbs = choose_limbs(fall)
        state.outgoing.write({
            life = options.life() state = code rest = state.rest floor = fall.floor
            hips = place("hips") head = place("head")
            left_shoulder = place("left_shoulder") right_shoulder = place("right_shoulder")
            limb_a = limbs[0] limb_a_pos = place(LIMBS[limbs[0]][0])
            limb_b = limbs[1] limb_b_pos = place(LIMBS[limbs[1]][0])
        })
    }
    fn acknowledge(rest: f32) {
        if state.ack && state.ack.ready() { state.ack.write(rest) }
    }
    // Peer: ask again when nothing has come for a body that hasn't settled,
    // or a settled one has been moved here.
    fn check_place() {
        let fall = current_fall()
        if !fall || fall.despawned { return }
        if state.settled {
            if !fall.ragdoll.frozen() || distance(place("hips"), state.settled_at) < LOST { return }
            state.settled = false
            state.rest_samples = 0
        } else if state.samples != state.samples_seen {
            state.samples_seen = state.samples
            return
        }
        acknowledge(0.0)
    }
    fn beat() {
        if !options.owner {
            check_place()
            return
        }
        if !state.outgoing { return }
        Profile.begin("ragdoll_sync.send")
        let fall = current_fall()
        if fall { send(fall) }
        Profile.end("ragdoll_sync.send")
    }

    // Peer: pull part toward position while it's off, or all the time while
    // someone holds the body (it would sag between pulls).
    fn correct(ragdoll: any, part: str, position: vec3, held: bool) {
        let anchor = state.anchors[part]
        let off = distance(place(part), position)
        let pulling = state.pulled[part] == true
        if !held && (off < PULL_UNTIL || (!pulling && off < PULL_FROM)) {
            let_go(ragdoll, part)
            return
        }
        if anchor {
            anchor.set_translation(position, "world")
        } else {
            anchor = T { name = options.name + "_ragdoll_" + part }
            options.root.attach(anchor)
            anchor.set_translation(position, "world")
            state.anchors[part] = anchor
            // Pulled from the next sample, once it stands there.
            return
        }
        if !pulling { ragdoll.grab(part, anchor) }
        state.pulled[part] = true
    }
    fn let_go(ragdoll: any, part: str) {
        if state.pulled[part] != true { return }
        state.pulled[part] = false
        ragdoll.release(state.anchors[part])
    }
    fn let_go_all(ragdoll: any) {
        for part in TORSO { let_go(ragdoll, part[0]) }
        for part in LIMBS { let_go(ragdoll, part[0]) }
    }
    fn receive(sample: any) {
        let fall = current_fall()
        if !fall || sample.life != options.life() { return }
        let ragdoll = fall.ragdoll
        if sample.state == HIDDEN {
            let_go_all(ragdoll)
            if !fall.despawned {
                fall.despawned = true
                let player = options.player()
                if player.lay.model_frame { player.lay.model_frame.set_rendered(false) }
            }
            acknowledge(sample.rest)
            return
        }
        ragdoll.set_floor(sample.floor)
        state.samples = state.samples + 1
        let held = sample.state == HELD
        let resting = sample.state == RESTING
        if state.samples <= FREE_SAMPLES && !held && !resting { return }
        if !resting {
            state.settled = false
            state.rest_samples = 0
        } else if state.settled {
            // The answer was lost, or it came to rest again before this heard
            // it had moved.
            if distance(state.settled_at, sample.hips) < PULL_FROM {
                acknowledge(sample.rest)
                return
            }
            state.settled = false
            state.rest_samples = 0
        }
        let a = LIMBS[Math.clamp(Math.floor(sample.limb_a), 0, len(LIMBS) - 1)][0]
        let b = LIMBS[Math.clamp(Math.floor(sample.limb_b), 0, len(LIMBS) - 1)][0]
        // A limb's reported place is only good until the next sample.
        for limb in LIMBS { if limb[0] != a && limb[0] != b { let_go(ragdoll, limb[0]) } }
        for part in TORSO { correct(ragdoll, part[0], sample[part[0]], held) }
        correct(ragdoll, a, sample.limb_a_pos, held)
        correct(ragdoll, b, sample.limb_b_pos, held)
        if !resting { return }
        state.rest_samples = state.rest_samples + 1
        if state.rest_samples >= REST_SAMPLES {
            state.settled = true
            state.settled_at = sample.hips
            let_go_all(ragdoll)
            ragdoll.freeze()
            acknowledge(sample.rest)
        }
    }

    fn disconnect() {
        state.generation = state.generation + 1
        state.outgoing = null
        state.ack = null
        state.acknowledged = 0.0
        if state.fall && state.fall.ragdoll.is_alive() { let_go_all(state.fall.ragdoll) }
        state.fall = null
    }
    fn connect(group: any, address: str) {
        disconnect()
        let generation = state.generation
        let name = options.name + ".ragdoll"
        if options.owner {
            state.outgoing = options.socket.publish(name).to(address).type(ragdoll_sample)
            group.attach(state.outgoing)
            let answers = options.socket.subscribe(name + ".ack").from(address).type(f32)
            group.attach(answers)
            on(answers, "UdpSample", fn(event) {
                if generation != state.generation { return }
                state.acknowledged = event.value
                if event.value == 0.0 {
                    state.rest_samples = 0
                    state.beats = MOVING_BEATS
                }
            })
            return
        }
        state.ack = options.socket.publish(name + ".ack").to(address).type(f32)
        group.attach(state.ack)
        let incoming = options.socket.subscribe(name).from(address).type(ragdoll_sample)
        group.attach(incoming)
        on(incoming, "UdpSample", fn(event) {
            if generation != state.generation { return }
            Profile.begin("ragdoll_sync.receive")
            receive(event.value)
            Profile.end("ragdoll_sync.receive")
        })
    }
    return { connect = connect disconnect = disconnect beat = beat }
}

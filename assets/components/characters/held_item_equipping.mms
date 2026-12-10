import { after_seconds } from "./target_combat.mms"

// A humanoid's hand reaching down to the hip on its side and back up to
// where it was: the motion for drawing a held item from a thigh slot or
// putting one there (docs/task/npc-mitten-weapon-loadouts.md).
//
// Works on a hand target moved by trs (an NPC's IK hand, such as
// practice_target's npc.right). The motion is computed at play time, not
// baked into a clip: an Animation's keyframes fix their actions when the
// clip is built, so "to this point and back" is two trs changes tweened by
// a Transition. The Transition is attached only during the reach, so aiming
// that sets the hand every frame is not smoothed at other times. The caller
// stops aiming while busy(). Timers dispatch on the animation clock: no
// per-frame script.
//
// options (all optional): down_seconds (0.35), hold_seconds (0.1, at the
// hip), up_seconds (0.35).
// reach(hand, hip, at_hip, done): hip is the point in the hand's parent
// space. at_hip() runs once the hand is down (swap the item there); done()
// once it is back. Returns false, doing nothing, while a reach is under way.
// Returns { root, reach, busy, cancel }. Attach root somewhere live.
let BEATS_PER_SECOND = 2.0

export fn held_item_equipping(options) {
    let down_seconds = 0.35
    let hold_seconds = 0.1
    let up_seconds = 0.35
    if options && options["down_seconds"] != null { down_seconds = options.down_seconds }
    if options && options["hold_seconds"] != null { hold_seconds = options.hold_seconds }
    if options && options["up_seconds"] != null { up_seconds = options.up_seconds }
    let state = { phase = null hand = null start = null transition = null at_hip = null done = null }
    let events = T {}
    let down = after_seconds(events, down_seconds + hold_seconds, "ReachedHip")
    let up = after_seconds(events, up_seconds, "ReachDone")
    let root = T { name = "held_item_equipping" events down up }

    fn tween(seconds) {
        if state.transition { state.transition.remove_subtree() }
        state.transition = Transition { duration_beats(seconds * BEATS_PER_SECOND) ease_in_out_sine() replace_same_target() }
        state.hand.attach(state.transition)
    }
    fn finish() {
        if state.transition { state.transition.remove_subtree() }
        state.transition = null
        state.phase = null
        state.hand = null
    }
    fn reach(hand, hip, at_hip, done) {
        if state.phase { return false }
        state.phase = "down"
        state.hand = hand
        state.start = hand.trs()
        state.at_hip = at_hip
        state.done = done
        tween(down_seconds)
        hand.trs({ translation = hip rotation_quat_xyzw = state.start.rotation_quat_xyzw scale = state.start.scale })
        down.play()
        return true
    }
    on(events, "DataEvent", fn(event) {
        if event == "ReachedHip" && state.phase == "down" {
            if state.at_hip { state.at_hip() }
            state.phase = "up"
            tween(up_seconds)
            state.hand.trs(state.start)
            up.play()
        } else if event == "ReachDone" && state.phase == "up" {
            let done = state.done
            finish()
            if done { done() }
        }
    })
    // Stops a reach where it is (the NPC went down), without callbacks.
    fn cancel() {
        if !state.phase { return }
        down.pause()
        up.pause()
        finish()
    }
    return { root = root reach = reach cancel = cancel busy = fn() { return state.phase != null } }
}

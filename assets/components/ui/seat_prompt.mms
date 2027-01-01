import { f32, str, vec3 } from "types"
import { button_prompt } from "./button_prompt.mms"

// Tells an XR player which button gets them into the seat they're looking at
// (its Mountable's verb: "press (B) to sit"), and for a few seconds after
// sitting down, out of it again. The engine decides what's on offer
// (rider.seat_offer(); the button is InputSettings.xr.seat_button()). It floats
// between the eyes and the seat, and is built only while it shows.
//
// rider: the player's Rider. head(): the T the headset drives, facing -Z (not the
// camera's: that hangs on the avatar's head bone, which has axes of its own).
// Attach the returned T under the player.
let AWAY = 0.75
let DOWN = 0.16
let UP_SECONDS = 4.0
// It stays put, from the eyes, until it's this far from where it belongs.
let SLACK = 0.25
let SETTLED = 0.02
let FOLLOW = 6.0

// Where a head facing -Z looks.
fn forward(q: any) -> vec3 {
    return [
        -2.0 * (q[0] * q[2] + q[3] * q[1]),
        -2.0 * (q[1] * q[2] - q[3] * q[0]),
        -1.0 + 2.0 * (q[0] * q[0] + q[1] * q[1]),
    ]
}
fn length(v: vec3) -> f32 { return Math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) }

export fn seat_prompt(name: str, rider: any, head: any) -> any {
    let root = T { name = name }
    let state = { sign = null left = 0.0 offset = null following = false tick = null }

    fn hide() {
        if state.sign { state.sign.remove_subtree() }
        state.sign = null
        state.tick.bypass(true)
    }
    // From the eyes to where it belongs.
    fn goal(offer: any, eye: any) -> vec3 {
        let toward = forward(eye.rotation_quat_xyzw)
        let away = AWAY
        if !offer.seated && offer.at != null {
            let e = eye.translation
            let to_seat = [offer.at[0] - e[0], offer.at[1] - e[1], offer.at[2] - e[2]]
            let distance = length(to_seat)
            if distance > 0.3 { toward = [to_seat[0] / distance, to_seat[1] / distance, to_seat[2] / distance] }
            away = Math.clamp(distance * 0.7, 0.45, AWAY)
        }
        // Not at the feet, for a seat that's low and near.
        let up = Math.clamp(toward[1], -0.35, 0.2)
        let flat = Math.max(Math.sqrt(toward[0] * toward[0] + toward[2] * toward[2]), 0.001)
        return [toward[0] / flat * away, up * away - DOWN, toward[2] / flat * away]
    }
    fn place(offer: any, dt: f32) {
        let eye = head().world_trs()
        let to = goal(offer, eye)
        if state.offset == null { state.offset = to }
        let o = state.offset
        let off = [to[0] - o[0], to[1] - o[1], to[2] - o[2]]
        let distance = length(off)
        if distance > SLACK { state.following = true }
        if distance < SETTLED { state.following = false }
        if state.following {
            let t = Math.min(1.0, FOLLOW * dt)
            state.offset = [o[0] + off[0] * t, o[1] + off[1] * t, o[2] + off[2] * t]
        }
        let e = eye.translation
        state.sign.set_translation([e[0] + state.offset[0], e[1] + state.offset[1], e[2] + state.offset[2]], "world")
        state.sign.look_at(e)
    }
    fn show(offer: any) {
        hide()
        let letter = "B"
        if InputSettings.xr.seat_button() == "a" { letter = "A" }
        let verb = offer.verb
        if offer.seated { verb = "get up" }
        let sign = button_prompt({ button = letter, verb = verb, name = name + "_card" })
        root.attach(sign)
        state.sign = sign
        state.offset = null
        place(offer, 0.0)
        state.tick.bypass(false)
    }
    fn refresh() {
        let offer = rider.seat_offer()
        if !offer { hide() return }
        state.left = UP_SECONDS
        show(offer)
    }
    state.tick = on_global("FrameTick", fn(event) {
        let offer = rider.seat_offer()
        if !offer { hide() return }
        if offer.seated {
            state.left = state.left - event.dt_sec
            if state.left <= 0.0 { hide() return }
        }
        place(offer, event.dt_sec)
    })
    state.tick.bypass(true)
    on(rider, "DataEvent", fn(event) { if event == "SeatOfferChanged" { refresh() } })
    on_global("DataEvent", fn(event) { if event == "InputSettingsChanged" && state.sign { refresh() } })
    return root
}

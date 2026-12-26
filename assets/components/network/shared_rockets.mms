import { f32, str, vec3, vec4 } from "types"
import { shared_impact } from "./shared_impact.mms"
import { rocket, apply_rocket_impact } from "../projectiles/rocket.mms"

// Rockets both players see fly. Only the machine that fires decides the hit;
// the other flies a copy from the same pose and velocity, which does no
// damage. Launches and hits share one ordered, resent channel, so a hit
// never arrives before its launch; each names its rocket by a number, so it
// ends the right copy where it landed. Shooting the peer's rocket down is
// decided where it was shot: the copy goes up there on both machines, and
// the shooter's own rocket ends (unless it has just hit something).
//
// Returns { launch(pose, velocity, fast, flight), hit(point, amount,
// rotation, flight), connect, disconnect }: launch tells the peer about
// `flight` (its root.flight), already flying here; hit applies its
// impact here and there.
type SharedRocketsOptions = {
    socket: any
    name: str
    on_explosion?: any    // (point), on both machines, at each hit
    on_launch?: any       // (pose), for the peer's rockets: sound and smoke
    launcher_exhaust?: bool
}

// Below 0, the channel's amount is a kind; hits' amounts are positive.
let LAUNCH = -1.0
let LAUNCH_FAST = -2.0
let SHOT_DOWN = -3.0

export fn shared_rockets(options: SharedRocketsOptions) -> any {
    // This machine's rockets, and its copies of the peer's; each side
    // numbers its own.
    let state = { flights = [] copies = [] launched = 0 }

    fn still_flying(list: any) -> any {
        let kept = []
        for flight in list { if flight.flying() { kept.push(flight) } }
        return kept
    }
    fn numbered(list: any, id: f32) -> any {
        for flight in list { if flight.shared_id == id && flight.flying() { return flight } }
        return null
    }
    fn explode(point: vec3, amount: f32, rotation: any) {
        apply_rocket_impact(point, amount, rotation)
        if options["on_explosion"] { options.on_explosion(point) }
    }
    // channel: set once it's built.
    let link = { channel = null }
    // The peer's rocket, shot down here.
    fn copy_shot_down(point: vec3, amount: f32, rotation: any, copy: any) {
        link.channel.send(point, SHOT_DOWN, rotation, null, copy.shared_id)
        explode(point, amount, rotation)
    }
    fn receive(point: vec3, amount: f32, rotation: any, velocity: any, id: any) {
        if amount == SHOT_DOWN {
            let flight = numbered(state.flights, id)
            if flight == null { return }
            flight.land()
            explode(point, flight.damage, rotation)
            return
        }
        if amount >= 0.0 {
            let copy = numbered(state.copies, id)
            if copy != null { copy.land() }
            explode(point, amount, rotation)
            return
        }
        let pose = { translation = point rotation_quat_xyzw = rotation scale = [1.0, 1.0, 1.0] }
        if options["on_launch"] { options.on_launch(pose) }
        let shown = rocket({ pose = pose source_velocity = velocity fast = amount == LAUNCH_FAST ghost = true
            linger_trail = options["launcher_exhaust"] launcher_exhaust = options["launcher_exhaust"]
            source_tool = null source_user = null impact = fn(at, damage, facing) {} shot_down = copy_shot_down })
        let copy = shown.flight
        copy.shared_id = id
        state.copies = still_flying(state.copies)
        state.copies.push(copy)
    }
    let channel = shared_impact({ socket = options.socket name = options.name apply = receive
        oriented = true velocity = true })
    link.channel = channel
    fn launch(pose: any, velocity: vec3, fast: any, flight: any) {
        let kind = LAUNCH
        if fast { kind = LAUNCH_FAST }
        state.launched = state.launched + 1
        flight.shared_id = state.launched
        state.flights = still_flying(state.flights)
        state.flights.push(flight)
        channel.send(pose.translation, kind, pose.rotation_quat_xyzw, velocity, flight.shared_id)
    }
    fn hit(point: vec3, amount: f32, rotation: any, flight: any) {
        let id = 0
        if flight != null && flight["shared_id"] != null { id = flight.shared_id }
        explode(point, amount, rotation)
        channel.send(point, amount, rotation, null, id)
    }
    return { launch = launch hit = hit connect = channel.connect disconnect = channel.disconnect }
}

import { f32, str, vec3, vec4 } from "types"
import { shared_impact } from "./shared_impact.mms"
import { rocket, apply_rocket_impact } from "../projectiles/rocket.mms"

// Rockets both players see fly. Only the machine that fires decides the hit;
// the other flies a copy from the same pose and velocity, which does no
// damage. Launches and hits share one ordered, resent channel, so a hit
// never arrives before its launch, and it ends the copy where it landed.
//
// Returns { launch(pose, velocity, fast), hit(point, amount, rotation),
// connect, disconnect }: launch tells the peer about a rocket already flying
// here; hit applies an impact here and there.
type SharedRocketsOptions = {
    socket: any
    name: str
    on_explosion?: any    // (point), on both machines, at each hit
    on_launch?: any       // (pose), for the peer's rockets: sound and smoke
    launcher_exhaust?: bool
}

// A launch is a negative amount in the channel; hits' are positive.
let LAUNCH = -1.0
let LAUNCH_FAST = -2.0

export fn shared_rockets(options: SharedRocketsOptions) -> any {
    let state = { copies = [] }

    // End the peer's rocket nearest the hit.
    fn land(point: vec3) {
        let kept = []
        let nearest = null
        let best = 0.0
        for copy in state.copies {
            if copy.is_alive() {
                let at = copy.flight_point()
                let dx = at[0] - point[0]
                let dy = at[1] - point[1]
                let dz = at[2] - point[2]
                let distance = dx * dx + dy * dy + dz * dz
                if nearest == null || distance < best {
                    if nearest != null { kept.push(nearest) }
                    nearest = copy
                    best = distance
                } else { kept.push(copy) }
            }
        }
        state.copies = kept
        if nearest != null { nearest.land() }
    }
    fn explode(point: vec3, amount: f32, rotation: any) {
        apply_rocket_impact(point, amount, rotation)
        if options["on_explosion"] { options.on_explosion(point) }
    }
    fn receive(point: vec3, amount: f32, rotation: any, velocity: any) {
        if amount >= 0.0 {
            land(point)
            explode(point, amount, rotation)
            return
        }
        let pose = { translation = point rotation_quat_xyzw = rotation scale = [1.0, 1.0, 1.0] }
        if options["on_launch"] { options.on_launch(pose) }
        let copy = rocket({ pose = pose source_velocity = velocity fast = amount == LAUNCH_FAST
            linger_trail = options["launcher_exhaust"] launcher_exhaust = options["launcher_exhaust"]
            source_tool = null source_user = null impact = fn(at, damage, facing) {} })
        state.copies.push(copy)
    }
    let channel = shared_impact({ socket = options.socket name = options.name apply = receive
        oriented = true velocity = true })
    fn launch(pose: any, velocity: vec3, fast: any) {
        let kind = LAUNCH
        if fast { kind = LAUNCH_FAST }
        channel.send(pose.translation, kind, pose.rotation_quat_xyzw, velocity)
    }
    fn hit(point: vec3, amount: f32, rotation: any) {
        explode(point, amount, rotation)
        channel.send(point, amount, rotation, [0.0, 0.0, 0.0])
    }
    return { launch = launch hit = hit connect = channel.connect disconnect = channel.disconnect }
}

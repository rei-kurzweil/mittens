import { f32, vec3, vec4 } from "types"

// A shot's start when its gun rides something (carrier_velocity): shots fly
// at the scene root, so the vehicle's velocity is added once, at launch.

type LaunchMotion = { local: vec3, max_speed: f32, inherited: bool }

// pose_rotation: the shot's, flying along its -Z. source: the vehicle's world
// velocity (null: none). Returns the shot's starting velocity in its own
// frame, and its speed cap: raised by what the vehicle adds along the flight,
// so a shot fired ahead still leaves at its full speed over the vehicle's.
// Fired behind, it keeps its usual cap.
export fn launch_motion(pose_rotation: vec4, source: any, start_speed: f32, max_speed: f32) -> LaunchMotion {
    if source == null { return { local = [0.0, 0.0, -start_speed] max_speed = max_speed inherited = false } }
    // source turned by the inverse of the pose's rotation.
    let x = -pose_rotation[0]
    let y = -pose_rotation[1]
    let z = -pose_rotation[2]
    let w = pose_rotation[3]
    let tx = 2.0 * (y * source[2] - z * source[1])
    let ty = 2.0 * (z * source[0] - x * source[2])
    let tz = 2.0 * (x * source[1] - y * source[0])
    let vx = source[0] + w * tx + (y * tz - z * ty)
    let vy = source[1] + w * ty + (z * tx - x * tz)
    let vz = source[2] + w * tz + (x * ty - y * tx)
    return {
        local = [vx, vy, vz - start_speed]
        max_speed = max_speed + Math.max(0.0, -vz)
        inherited = vx * vx + vy * vy + vz * vz > 0.01
    }
}

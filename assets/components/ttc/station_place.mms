import { f32, vec3 } from "types"

// Where things stand in a Line 1 station (one of ttc_line_1's stops), in the
// scene's coordinates: weapons, trucks and shields stay out of the station's
// own transform, since they leave it. Station frame: Z along the platforms,
// +X the east wall, y 0 the platform floor.
// Returns { yaw, point(x, y, z) }.
type StationPlace = { yaw: f32, point: any }

export fn station_place(stop: any) -> StationPlace {
    let pose = stop.frame.trs()
    let origin = pose.translation
    let q = pose.rotation_quat_xyzw
    let yaw = 2.0 * Math.atan2(q[1], q[3])
    let c = Math.cos(yaw)
    let s = Math.sin(yaw)
    return { yaw = yaw
        point = fn(x: f32, y: f32, z: f32) -> vec3 {
            return [origin[0] + x * c + z * s, origin[1] + y, origin[2] - x * s + z * c]
        } }
}

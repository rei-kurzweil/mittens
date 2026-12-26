import { sta_ammo_cabinet, ROCKET_RESTOCK_SECONDS } from "./sta_ammo_cabinet.mms"

// loose: null, or, for a cabinet on something that moves (at and yaw in its
// frame), a T at the scene's origin (weapon_restock's hold_until_taken).
export fn radio_tower_rocket_cabinet(name: str, at: vec3, yaw: f32, hide_beyond: f32, loose: any) -> any {
    let label = name + "_silver"
    let stock = sta_ammo_cabinet(label, {
        shelves = 3 fast = true restock_seconds = ROCKET_RESTOCK_SECONDS beats_per_second = 2.0 loose = loose
    })
    let root = T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0) {
        name = name
        LOD.hysteresis(1.0) {
            stock
            LOD.level(hide_beyond) {}
        }
    }
    let approach = [at[0] + 0.9 * Math.sin(yaw), at[1], at[2] + 0.9 * Math.cos(yaw)]
    return { root = root stock = stock label = label approach = approach }
}

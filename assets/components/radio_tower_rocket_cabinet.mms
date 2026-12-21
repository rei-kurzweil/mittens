import { sta_ammo_cabinet } from "./sta_ammo_cabinet.mms"

export fn radio_tower_rocket_cabinet(name: str, at: vec3, yaw: f32, hide_beyond: f32) -> any {
    let label = name + "_silver"
    let stock = sta_ammo_cabinet(label, {
        shelves = 3 fast = true restock_seconds = 300.0 beats_per_second = 2.0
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

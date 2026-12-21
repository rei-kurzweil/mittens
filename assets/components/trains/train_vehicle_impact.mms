import { shared_impact } from "../network/shared_impact.mms"
import { rocket_explosion, sta_rocket_damage } from "../projectiles/rocket_explosion.mms"

export fn train_vehicle_impact(train: any, fleet: any, socket: any, name: str) -> any {
    // One strike clears the pickup's 16-point carving threshold and leaves
    // a healthy pickup's wheels and engine operable.
    let damage = 2.0 * sta_rocket_damage(false)
    let impact = shared_impact({ socket = socket name = name apply = fn(point, amount, rotation) {
        Damage.at(point[0], point[1], point[2], 2.5, amount).blast(10.0, 14.0, 8.0)
        rocket_explosion(point, rotation)
    } })
    let state = { elapsed = 0.0 last = {} }
    on(world, "FrameTick", fn(event) { state.elapsed = state.elapsed + event.dt_sec })
    train.on_strike(fn(event, car) {
        if train.speed() < 0.5 { return }
        let index = fleet.truck_index(event.movement_target)
        if index < 0 { return }
        let key = "" + index
        if state.last[key] != null && state.elapsed - state.last[key] < 2.0 { return }
        state.last[key] = state.elapsed
        let p = event.movement_target.world_trs().translation
        let direction = train.nose_direction()
        impact.hit([p[0] - direction[0] * 0.65, p[1] + 0.5, p[2] - direction[1] * 0.65], damage, null)
    })
    return impact
}

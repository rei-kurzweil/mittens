import { f32, str, vec3, vec4 } from "types"
import { shared_impact } from "../network/shared_impact.mms"
import { rocket_explosion, sta_rocket_damage } from "../projectiles/rocket_explosion.mms"

// What a moving train does to whatever it hits at full strength:
//   its front, the way it's going: two rockets' worth of damage;
//   under it (between the track and the floor of a car): one rocket's worth,
//     again every UNDER_REST seconds.
// Its sides, its roof and riding inside do nothing, and neither does a train
// slower than MIN_SPEED. Trucks take it as a blast, which throws them clear.
//
// options: name, socket (or null), train (a train's `motion`: { cars
// (subway_car results from the train's -Z end to its +Z end), velocity() (m/s
// toward +Z, negative the other way), following() (true while another machine
// runs the train), optional max_speed (m/s, scales strikes by speed / max_speed) }).
// Each machine looks after its own player. Trucks and raiders are struck by
// whoever runs the train, and the blast on a truck is shared.
// Returns { add_player(position, hit) (position(): where their feet are;
// hit(points)), add_trucks(fleet) (sakura_pickup_fleet), add_raiders(group)
// (group(): subway_mitten_raiders' result, or null), connect(group, address),
// disconnect() }.
type TrainStrikesOptions = { name: str, socket: any, train: any }

let MIN_SPEED = 0.5
// Something this close in front is hit: it may be pushed along ahead of the
// train without ever being inside it.
let REACH = 0.3
// The track bed can be this far under the rail tops.
let BED_DROP = 0.65
// Feet lower than this under a car's floor aren't aboard it.
let BELOW_FLOOR = 0.3
let FRONT_REST = 2.0
let UNDER_REST = 1.0
// Player points; 6 is a rocket (shared_player_health).
let ROCKET_POINTS = 6.0
// The inner rocket blast against a raider (npc_mitten/health.mms).
let RAIDER_ROCKET_POINTS = 5.88
let RAIDER_ROCKET_SHIELD = 60.0
let BODY_HALF = 0.22
// The shield mount is this far above a raider's feet.
let RAIDER_MIDDLE = 0.96
let MAX_RAIDERS = 4
let TRUCK_HALF_WIDTH = 0.95
let TRUCK_HALF_LENGTH = 2.2

fn turned(q: vec4, v: vec3) -> vec3 {
    let t = [2.0 * (q[1] * v[2] - q[2] * v[1]), 2.0 * (q[2] * v[0] - q[0] * v[2]), 2.0 * (q[0] * v[1] - q[1] * v[0])]
    return [v[0] + q[3] * t[0] + q[1] * t[2] - q[2] * t[1],
        v[1] + q[3] * t[1] + q[2] * t[0] - q[0] * t[2],
        v[2] + q[3] * t[2] + q[0] * t[1] - q[1] * t[0]]
}

// A world point in the frame of a pose (scale 1).
fn seen_from(pose: any, p: vec3) -> vec3 {
    let q = pose.rotation_quat_xyzw
    let o = pose.translation
    return turned([-q[0], -q[1], -q[2], q[3]], [p[0] - o[0], p[1] - o[1], p[2] - o[2]])
}

export fn train_strikes(options: TrainStrikesOptions) -> any {
    let train = options.train
    let cars = train.cars
    let max_speed = train["max_speed"]
    let span = 0.0
    for car in cars { span = span + car.length + 2.0 }
    let targets = []
    let trucks = { impact = null }
    let clock = { now = 0.0 }

    // strike(rockets, position, direction). gap: how far ahead of the train's
    // front it was last frame.
    fn target(shared: bool, strike: any) -> any {
        return { shared = shared strike = strike gap = null ready_at = 0.0 }
    }
    // feet: a world position. facing: a truck's rotation, or null for a body.
    fn check(one: any, feet: vec3, facing: any, poses: any, speed: f32, strength: f32, way: f32, dt: f32) {
        let nose = 0
        if way > 0.0 { nose = len(cars) - 1 }
        let car = cars[nose]
        let at = seen_from(poses[nose], feet)
        if Math.abs(at[2]) > span + 10.0 || Math.abs(at[0]) > span + 10.0 {
            one.gap = null
            return
        }
        let forward = turned(poses[nose].rotation_quat_xyzw, [0.0, 0.0, way])
        let half_across = BODY_HALF
        let half_along = BODY_HALF
        if facing != null {
            let f = turned(facing, [0.0, 0.0, 1.0])
            let along = Math.min(Math.abs(f[0] * forward[0] + f[1] * forward[1] + f[2] * forward[2]), 1.0)
            let across = Math.sqrt(1.0 - along * along)
            half_along = along * TRUCK_HALF_LENGTH + across * TRUCK_HALF_WIDTH
            half_across = across * TRUCK_HALF_LENGTH + along * TRUCK_HALF_WIDTH
        }
        let ahead = at[2] * way - car.length / 2.0
        let gap = ahead - half_along
        let before = one.gap
        one.gap = gap
        if clock.now < one.ready_at { return }

        if gap <= REACH && Math.abs(at[0]) < car.width / 2.0 + half_across - 0.1
            && at[1] > -BED_DROP && at[1] < car.roof_top - 0.08 {
            let low = at[1] < car.floor_top - BELOW_FLOOR
            // The front reached it since the last frame.
            let met = before != null && before > 0.0 && before <= 3.0
            // Level with the floor it may be someone riding at the front, who
            // keeps their distance; anyone else, the train closes in on.
            let closing = before != null && before - gap > 0.3 * speed * dt
            if (low && (ahead > 0.0 || met)) || (met && closing) {
                one.ready_at = clock.now + FRONT_REST
                one.strike(2.0 * strength, feet, forward)
                return
            }
        }
        for i in range(len(cars)) {
            let under = seen_from(poses[i], feet)
            if Math.abs(under[0]) < cars[i].width / 2.0 && Math.abs(under[2]) < cars[i].length / 2.0
                && under[1] > -BED_DROP && under[1] < cars[i].floor_top - BELOW_FLOOR {
                one.ready_at = clock.now + UNDER_REST
                one.strike(strength, feet, forward)
                return
            }
        }
    }
    on(world, "FrameTick", fn(event) {
        clock.now = clock.now + event.dt_sec
        let velocity = train.velocity()
        let speed = Math.abs(velocity)
        if speed < MIN_SPEED {
            for one in targets { one.gap = null }
            return
        }
        let strength = 1.0
        if max_speed { strength = Math.min(speed / max_speed, 1.0) }
        let way = 1.0
        if velocity < 0.0 { way = -1.0 }
        let poses = []
        for car in cars { poses.push(car.root.world_trs()) }
        let following = train.following()
        for one in targets {
            if one.shared && following { continue }
            let pose = one.pose()
            if pose { check(one, pose.translation, pose.facing, poses, speed, strength, way, event.dt_sec) }
            else { one.gap = null }
        }
    })

    fn add_player(position: any, hit: any) {
        let one = target(false, fn(rockets: f32, at: vec3, forward: vec3) { hit(rockets * ROCKET_POINTS) })
        one.pose = fn() -> any { return { translation = position() facing = null } }
        targets.push(one)
    }
    fn add_trucks(fleet: any) {
        let rocket_damage = sta_rocket_damage(false)
        let impact = shared_impact({ socket = options.socket name = options.name apply = fn(point: vec3, amount: f32, rotation: any) {
            // Both peers derive the shove from the same replicated damage.
            let strength = 1.0
            if max_speed { strength = amount / (2.0 * rocket_damage) }
            Damage.at(point[0], point[1], point[2], 2.5, amount).blast(10.0, 14.0 * strength, 8.0 * strength)
            rocket_explosion(point, rotation)
        } })
        trucks.impact = impact
        fn add(index: f32) {
            let one = target(true, fn(rockets: f32, at: vec3, forward: vec3) {
                // From the train's side of it, so it's thrown forward.
                impact.hit([at[0] - forward[0] * 0.65, at[1] + 0.5, at[2] - forward[2] * 0.65],
                    rockets * rocket_damage, null)
            })
            one.pose = fn() -> any {
                let pose = fleet.truck_pose(index)
                if !pose { return null }
                return { translation = pose.translation facing = pose.rotation_quat_xyzw }
            }
            targets.push(one)
        }
        for i in range(fleet.slot_count) { add(i) }
    }
    fn add_raiders(group: any) {
        fn add(index: f32) {
            fn current() -> any {
                let squad = group()
                if squad { return squad.train_target(index) }
                return null
            }
            let one = target(true, fn(rockets: f32, at: vec3, forward: vec3) {
                if !max_speed {
                    for hit in range(rockets) { group().rocket_splash([at[0], at[1] + RAIDER_MIDDLE, at[2]]) }
                    return
                }
                let npc = current()
                let shield = Math.min(npc.shield_integrity(), rockets * RAIDER_ROCKET_SHIELD)
                npc.take_damage(rockets * RAIDER_ROCKET_POINTS, shield)
            })
            one.pose = fn() -> any {
                let npc = current()
                if !npc || !npc.alive() { return null }
                let p = npc.center()
                return { translation = [p[0], p[1] - RAIDER_MIDDLE, p[2]] facing = null }
            }
            targets.push(one)
        }
        for i in range(MAX_RAIDERS) { add(i) }
    }
    return { add_player = add_player add_trucks = add_trucks add_raiders = add_raiders
        connect = fn(group: any, address: any) { if trucks.impact { trucks.impact.connect(group, address) } }
        disconnect = fn() { if trucks.impact { trucks.impact.disconnect() } } }
}

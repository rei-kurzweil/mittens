import { practice_target } from "../target_practice.mms"
import { mitten_antagonist } from "../characters/target_combat.mms"
import { subway_line_segments } from "./subway_loop_layout.mms"

// NPC Mitten raiders for the Subway Station (docs/task/subway-npc-raiders.md):
// as many as the control state's count (the security room's paw buttons),
// up to four, each with a plasma rifle.
//
// With a train they ride it: each starts standing in a car (riding it by
// being attached to the car), fighting whoever they see through the
// windows, and gets off onto the platform when the train stops at the
// central station. One that goes down after getting off comes back on the
// train. Without a train they start on the platform of one of the line's
// end towns (east and west in turn) and respawn there.
//
// Not yet: walking from the platform up to the security room; trucks (only
// once a road reaches the mountain's inside, or when a player is seen
// outside).
//
// Run by the host (it spawns and removes them); not yet shown to the other
// player.
//
// options: layout, control (subway_control_state), player (the local
// player: they aim at its head), host, train (optional: subway_loop_train),
// on_player_hit(points) and player_alive() (optional: combat health).
// Returns { root, positions() ([[x, y, z]] of those out) }.
let MAX = 4

export fn subway_mitten_raiders(options) {
    let layout = options.layout
    let control = options.control
    let segments = subway_line_segments(layout)
    let platform_top = layout.rail_y + layout.car_floor
    // On each end platform, north of the track (as the platforms stand).
    let east = segments[8].to
    let west = segments[0].from
    let spots = [
        [east[0] - 12.0, platform_top, east[1] - 3.6],
        [west[0] + 12.0, platform_top, west[1] - 3.6],
        [east[0] - 22.0, platform_top, east[1] - 3.6],
        [west[0] + 22.0, platform_top, west[1] - 3.6],
    ]
    let train = options["train"]
    let platform = layout.platform
    let root = T { name = "subway_mitten_raiders" }
    let slots = []
    for i in range(MAX) { slots.push({ current = null spawns = 0 aboard = false replace = false }) }
    // On the train: two to a car, either side of the aisle, a few metres apart.
    fn train_spot(i) {
        let cars = train.cars()
        let car = cars[i % len(cars)]
        let side = 0.55
        if Math.floor(i / len(cars)) % 2 == 1 { side = -0.55 }
        let along = -3.0 + Math.floor(i / len(cars)) * 6.0
        return { car = car position = [side, car.floor_top, along] }
    }
    fn spawn(i) {
        let slot = slots[i]
        if slot.current { return }
        slot.spawns = slot.spawns + 1
        let name = "subway_mitten_" + i
        let position = spots[i]
        let ride = null
        if train {
            ride = train_spot(i)
            position = ride.position
        }
        let target = practice_target({
            prefix = name avatar = "mitten" use_xr = true use_desktop = false
            position = position yaw = Math.pi strafe = 0.0
            // Back up after getting off the train: a fresh one boards instead.
            on_respawn = fn() { if !slot.aboard && train { slot.replace = true } }
            combat = mitten_antagonist player = options.player.head
            weapon = "plasma" weapon_name = name + "_plasma_" + slot.spawns
            on_player_hit = options["on_player_hit"] player_alive = options["player_alive"]
        })
        if ride {
            ride.car.root.attach(target.root)
            slot.aboard = true
        } else {
            root.attach(target.root)
        }
        slot.current = target
    }
    fn remove(i) {
        let slot = slots[i]
        if !slot.current { return }
        slot.current.remove()
        slot.current = null
    }
    // Match the count: the first `count` slots out, the rest removed.
    fn reconcile() {
        if !options.host { return }
        for i in range(MAX) {
            if i < control.state.mittens { spawn(i) } else { remove(i) }
        }
    }
    control.listen(fn(kind, index) { if kind == "mittens" { reconcile() } })
    // At the central station everyone aboard steps off onto the platform,
    // beside where they stood in the car.
    fn disembark(slot) {
        let body = slot.current.root
        let pose = body.world_trs()
        body.detach()
        root.attach(body)
        let at = pose.translation
        body.world_trs({ translation = [at[0], platform.top, platform.edge_z - 1.2]
            rotation_quat_xyzw = pose.rotation_quat_xyzw scale = pose.scale })
        slot.aboard = false
    }
    if train {
        on(train.root, "DataEvent", fn(event) {
            if event != "TrainArrived_Central_Station" || !options.host { return }
            for slot in slots { if slot.current && slot.aboard { disembark(slot) } }
        })
        // A raider back up off the train is swapped for a fresh one aboard
        // (its own respawn would stand it where it first stood in the car's
        // frame, now the scene's).
        on(world, "FrameTick", fn(event) {
            for i in range(MAX) {
                if slots[i].replace {
                    slots[i].replace = false
                    remove(i)
                    if i < control.state.mittens { spawn(i) }
                }
            }
        })
    }
    reconcile()
    // Where the raiders out now are (their centres), for maps.
    fn positions() {
        let out = []
        for slot in slots { if slot.current { out.push(slot.current.center()) } }
        return out
    }
    return { root = root positions = positions }
}

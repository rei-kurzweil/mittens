import { practice_target } from "../target_practice.mms"
import { mitten_antagonist } from "../characters/target_combat.mms"
import { subway_line_segments } from "./subway_loop_layout.mms"

// NPC Mitten raiders for the Subway Station (docs/task/subway-npc-raiders.md):
// as many as the control state's count (the security room's paw buttons),
// up to four, each with a plasma rifle, spawning on the platform of one of
// the line's end towns (east and west in turn) and respawning there.
//
// First step: they fight whoever they see from where they spawn. Next: a
// pickup or the train to the central station, then the way up to the
// security room.
//
// Run by the host (it spawns and removes them); not yet shown to the other
// player.
//
// options: layout, control (subway_control_state), player (the local
// player: they aim at its head), host, on_player_hit(points) and
// player_alive() (optional: combat health).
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
    let root = T { name = "subway_mitten_raiders" }
    let slots = []
    for i in range(MAX) { slots.push({ current = null spawns = 0 }) }
    fn spawn(i) {
        let slot = slots[i]
        if slot.current { return }
        slot.spawns = slot.spawns + 1
        let name = "subway_mitten_" + i
        let target = practice_target({
            prefix = name avatar = "mitten" use_xr = true use_desktop = false
            position = spots[i] yaw = Math.pi strafe = 0.0
            combat = mitten_antagonist player = options.player.head
            weapon = "plasma" weapon_name = name + "_plasma_" + slot.spawns
            on_player_hit = options["on_player_hit"] player_alive = options["player_alive"]
        })
        root.attach(target.root)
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
    reconcile()
    // Where the raiders out now are (their centres), for maps.
    fn positions() {
        let out = []
        for slot in slots { if slot.current { out.push(slot.current.center()) } }
        return out
    }
    return { root = root positions = positions }
}

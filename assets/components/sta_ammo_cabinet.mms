import { moving_restock_slot } from "./weapons/weapon_restock.mms"
import { sta_rocket_ammo } from "./projectiles/sta_rocket_ammo.mms"

fn panel(position, size, color) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// How long a used round takes to come back in the scenes' cabinets.
export let ROCKET_RESTOCK_SECONDS: f32 = 60.0

// options (optional): shelves (default 4, five rounds each) and fast (true
// for all silver, false for all red; by default they alternate),
// restock_seconds (rounds come back), beats_per_second, and loose (for a
// cabinet that moves, weapon_restock's hold_until_taken).
export fn sta_ammo_cabinet(label, options) {
    let frame = [0.27, 0.30, 0.33]
    let shelves = [0.43, 0.46, 0.49]
    let rows = 4
    let fast = null
    let restock_seconds = null
    let beats_per_second = 2.0
    let loose = null
    if options {
        restock_seconds = options["restock_seconds"]
        if options["beats_per_second"] != null { beats_per_second = options.beats_per_second }
        if options["shelves"] != null { rows = options.shelves }
        fast = options["fast"]
        loose = options["loose"]
    }
    let height = 0.24 + 0.43 * rows
    fn is_fast(row, column) {
        if fast == null { return (row + column) % 2 == 1 }
        return fast
    }
    return T {
        name = label
        panel([0.0, height * 0.5, -0.18], [0.96, height, 0.05], frame)
        for side in [-1.0, 1.0] {
            panel([side * 0.46, height * 0.5, 0.01], [0.04, height, 0.43], frame)
        }
        panel([0.0, height - 0.02, 0.01], [0.88, 0.04, 0.43], frame)
        panel([0.0, 0.075, 0.01], [0.88, 0.15, 0.43], frame)
        for row in range(rows) {
            T.position(0.0, 0.18 + 0.43 * row, 0.0) {
                name = label + "_shelf_" + row
                panel([0.0, -0.025, 0.01], [0.88, 0.05, 0.43], shelves)
                for column in range(5) {
                    T.position((column - 2) * 0.15, 0.179, 0.10).rotation(Math.pi / 2, 0.0, 0.0) {
                        let silver = is_fast(row, column)
                        moving_restock_slot(label + "_round_" + row + "_" + column, restock_seconds, beats_per_second,
                            fn(name) { return sta_rocket_ammo(name, silver) }, loose)
                    }
                }
            }
        }
    }
}

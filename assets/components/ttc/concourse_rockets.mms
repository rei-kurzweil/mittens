import { f32, str, vec3 } from "types"
import { shared_sta_launcher } from "../weapons/shared_sta_launcher.mms"
import { weapon_lod } from "../weapons/weapon_lod.mms"
import { ammo_restock_slot } from "../weapons/weapon_restock.mms"
import { sta_rocket_ammo } from "../projectiles/sta_rocket_ammo.mms"
import { ROCKET_RESTOCK_SECONDS } from "../sta_ammo_cabinet.mms"
import { EQUIPMENT_HIDE } from "../radio_tower_armory.mms"
import { shared_events } from "../network/shared_events.mms"

type ConcourseRocketsOptions = {
    concourse: any
    player: any
    pointers: any
    grips: any
    socket: any
    rank: f32
    mounts: any
    can_fire: any
    on_explosion: any
}

let NAME = "ttc_union_concourse"
let CRATE_COLOR = [0.25, 0.30, 0.22]

fn panel(at: vec3, size: vec3) -> any {
    return T.position(at[0], at[1], at[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(CRATE_COLOR[0], CRATE_COLOR[1], CRATE_COLOR[2], 1.0) }
    }
}

fn rocket_crate() -> any {
    let shell = CombineMesh {
        panel([0.0, 0.24, 0.0], [1.1, 0.48, 0.9])
        for side in [-1.0, 1.0] {
            panel([side * 0.53, 0.53, 0.0], [0.04, 0.1, 0.9])
            panel([0.0, 0.53, side * 0.43], [1.02, 0.1, 0.04])
        }
    }
    return T {
        name = NAME + "_rocket_crate"
        shell
        T.position(0.0, 0.24, 0.0) { Zone.cube([0.55, 0.24, 0.45]) { Collidable.static() {} } }
        for row in range(2) {
            for col in range(5) {
                T.position((col - 2) * 0.17, 0.53, (row - 0.5) * 0.38) {
                    ammo_restock_slot(NAME + "_round_" + row + "_" + col, ROCKET_RESTOCK_SECONDS, 2.0,
                        fn(name: str) -> any { return sta_rocket_ammo(name, true) })
                }
            }
        }
    }
}

// Only the upstairs hall triggers construction. The main room region also
// reaches down the stairs, so use the hall's own bounds for this one shot.
export fn concourse_rockets(options: ConcourseRocketsOptions) -> any {
    let concourse = options.concourse
    let at = concourse.supply_at
    let center = concourse.region[0]
    let half = concourse.region[1]
    let entrance = Zone.cube([half[0], half[1] - 0.3, half[2]]).enable_events() { name = NAME + "_supply_trigger" }
    let trigger = T.position(center[0], center[1], center[2]) { entrance }
    concourse.frame.attach(trigger)
    let state = { weapons = [] opened = false group = null address = null }

    fn open() {
        if state.opened { return }
        state.opened = true
        trigger.remove_subtree()
        let crate = rocket_crate()
        let supply = T.position(at[0], at[1], at[2]).rotation(0.0, Math.pi / 2.0, 0.0) {
            name = NAME + "_rocket_supply"
            weapon_lod(EQUIPMENT_HIDE, crate)
            T.position(1.45, 0.4, 0.0) {
                panel([0.0, 0.0, 0.0], [1.22, 0.8, 0.82])
                Zone.cube([0.61, 0.4, 0.41]) { Collidable.static() {} }
            }
            for i in range(2) {
                let label = NAME + "_launcher_" + i
                let launcher = shared_sta_launcher(label, {
                    weapon_id = label socket = options.socket rank = options.rank mounts = options.mounts
                    left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
                    hide_beyond = EQUIPMENT_HIDE can_fire = options.can_fire on_explosion = options.on_explosion
                    restock_beats_per_second = 2.0 restock_seconds = 300.0 return_when_taken = true
                })
                state.weapons.push(launcher)
                options.grips.push(launcher.grip)
                T.position(1.45 + (i - 0.5) * 0.56, 0.88, 0.0) { launcher.root }
            }
        }
        concourse.frame.attach(supply)
        if options.socket {
            for launcher in state.weapons {
                for pointer in options.pointers { launcher.bind_pointer(pointer) }
                if state.group { launcher.connect(state.group, state.address) }
            }
        }
    }
    let activation = shared_events({ socket = options.socket name = NAME + ".supply" apply = fn(event: str) { open() } })
    on(entrance, "ZoneEntered", fn(event) {
        if event.movement_target != options.player { return }
        open()
        activation.send("open")
    })
    fn connect(group: any, address: str) {
        activation.connect(group, address)
        state.group = group
        state.address = address
        if !state.opened { return }
        activation.send("open")
        for launcher in state.weapons { launcher.connect(group, address) }
    }
    fn disconnect() {
        activation.disconnect()
        state.group = null
        state.address = null
        for launcher in state.weapons { launcher.disconnect() }
    }
    return { connect = connect disconnect = disconnect }
}

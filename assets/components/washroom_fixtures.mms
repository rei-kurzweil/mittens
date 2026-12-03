import { ship_box, ship_lamp } from "./ship_parts.mms"
import { paper_towel_machine } from "./paper_towel_machine.mms"
import { faucet } from "./faucet.mms"

// Wall fixtures face +Z; callers rotate them to the room's wall.
export fn hand_dryer() {
    return T {
        name = "hand_dryer"
        CombineMesh {
            Material(MaterialDefinition.anime())
            ship_box([0.0, 0.0, 0.0], [0.38, 0.48, 0.20], [0.77, 0.80, 0.73])
            ship_box([0.0, -0.11, 0.105], [0.29, 0.15, 0.015], [0.15, 0.22, 0.21])
            for row in range(4) {
                ship_box([0.0, -0.16 + row*0.035, 0.118], [0.27, 0.012, 0.014], [0.46, 0.53, 0.49])
            }
            ship_box([0.0, -0.245, 0.03], [0.23, 0.012, 0.10], [0.07, 0.12, 0.12])
        }
        ship_lamp([0.0, 0.11, 0.108], [0.03, 0.015, 0.01], [0.20, 0.66, 0.60])
    }
}

// The working dispenser (paper_towel_machine.mms): towels pull out.
export fn paper_towel_dispenser(name) {
    return paper_towel_machine({ name = name })
}

// A vessel basin standing on a counter (R.lathe: a rounded foot, a
// bevelled rim and a smooth inside) with a chrome faucet behind it; the
// origin is on the counter at the basin's middle, the faucet toward -Z.
// For basins set into a counter, see sink_counter.mms.
let VESSEL = [
    [0.10, 0.0], [0.135, 0.012], [0.175, 0.04], [0.205, 0.08], [0.218, 0.115],
    [0.222, 0.130], [0.218, 0.138], [0.210, 0.142], [0.202, 0.140], [0.197, 0.133],
    [0.190, 0.105], [0.165, 0.065], [0.120, 0.035], [0.065, 0.020], [0.0, 0.017],
]
export fn washroom_sink() {
    let tap = faucet({ name = "washroom_sink_faucet" reach = 0.28 height = 0.22 water_to = 0.02 })
    let root = T {
        name = "washroom_sink"
        CombineMesh {
            Material(MaterialDefinition.anime())
            T.scale(1.0, 1.0, 1.35) {
                R.lathe(VESSEL, 32) { C.rgba(0.88, 0.90, 0.83, 1.0) }
                T.position(0.0, 0.019, 0.0).rotation(-Math.pi/2.0, 0.0, 0.0).scale(0.05, 0.05, 1.0) {
                    R.circle_2d() { C.rgba(0.18, 0.20, 0.21, 1.0) }
                }
            }
        }
        T.position(0.0, 0.0, -0.33) { tap }
    }
    root.faucet = tap
    return root
}

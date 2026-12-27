import { f32, str } from "types"
import { sakura_pickup_fleet } from "../vehicles/sakura_pickup_fleet.mms"
import { mountable_turret } from "../mountable_turret.mms"
import { after_seconds } from "../characters/target_combat.mms"
import { station_place } from "./station_place.mms"

// The pickup on College's west platform, a machine-gun turret on the back of
// its bed facing out over the tailgate (Radio Tower's truck). Wrecked, it's
// replaced there TRUCK_BACK_SECONDS later. It draws only while the room it's
// in does.
//
// options: name, line (ttc_line_1's result), socket, rank, can_fire(user),
// on_hit(hit).
// Returns { root, ship_input(kind, event), tick(dt), connect(group, address),
// disconnect(), home (where it stands), replace() (a fresh one there), fleet
// ({ truck_at(index), bind_riders_at(index, hooks) } for a crew of NPCs,
// { truck_pose(index), slot_count } for the train) }.
type CollegeTruckOptions = { name: str, line: any, socket: any, rank: f32, can_fire: any, on_hit: any }

let STATION = "college"
let TRUCK_BACK_SECONDS = 12.0
let COLOR = [0.87, 0.76, 0.51]
// The turret in the bed's cargo frame (the bed's floor is 0.04 below it).
let TURRET_AT = [0.0, -0.04, 0.52]
let LOOK_SECONDS = 0.25
// Half a side platform's width: the truck stands in its middle.
let PLATFORM_HALF = 3.0

export fn college_truck(options: CollegeTruckOptions) -> any {
    let graph = options.line.graph
    let stop = null
    for one in options.line.stops { if one.id == STATION { stop = one } }
    let station = station_place(stop)
    // A side-platform station is even: its west wall is as far out as its east.
    let at = station.point(PLATFORM_HALF - stop.east_wall, 0.0, 0.0)
    let state = { turret = null wrecked = false look = 0.0 crew = null }

    fn cargo(vehicle_id: str) -> any {
        let turret = mountable_turret(options.name + "_turret", {
            socket = options.socket channel = vehicle_id + ".turret" separate_footing = true gun = "machine"
            left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            can_fire = options.can_fire on_hit = options.on_hit
        })
        state.turret = turret
        let turret_root = turret.root
        let turret_footing = turret.footing
        // Bind with let: a component written inline in a table stays unbuilt.
        let mounted = T {
            name = options.name + "_cargo"
            T.position(TURRET_AT[0], TURRET_AT[1], TURRET_AT[2]).rotation(0.0, Math.pi, 0.0) { turret_root }
        }
        let footing = T.position(TURRET_AT[0], TURRET_AT[1], TURRET_AT[2]).rotation(0.0, Math.pi, 0.0) { turret_footing }
        return { root = mounted footing = footing connect = turret.connect disconnect = turret.disconnect turret_npc = turret.npc }
    }
    let fleet = sakura_pickup_fleet(options.socket, options.rank, null, at[1], true, null, {
        slots = [{ x = at[0] y = at[1] z = at[2] yaw = station.yaw color = COLOR }]
        bed_cargo = cargo
    })
    let events = T { name = options.name + "_events" }
    let delay = after_seconds(events, TRUCK_BACK_SECONDS, "TruckBack")
    events.attach(delay)
    // Both machines see the wreck and count: whichever is first replaces it
    // on both, and the other finds a sound truck.
    on(events, "DataEvent", fn(event) {
        if event == "TruckBack" && state.wrecked { fleet.respawn_one(0) }
    })
    fleet.bind_riders({
        spawn = fn(truck: any, chassis: any) {
            state.wrecked = false
            truck.set_on_wrecked(fn() {
                state.wrecked = true
                delay.play()
            })
            if state.crew { state.crew.spawn(truck, chassis) }
        }
        retire = fn() { if state.crew { state.crew.retire() } }
    })
    fn visible_at(point: any) -> bool {
        let room = graph.locate(point)
        return !room || graph.loaded(room)
    }
    let fleet_root = fleet.root
    let root = T { name = options.name fleet_root events }
    return { home = at replace = fn() { fleet.respawn_one(0) }
        fleet = { truck_at = fleet.truck_at truck_pose = fleet.truck_pose slot_count = fleet.slot_count
            bind_riders_at = fn(index: f32, hooks: any) { state.crew = hooks } }
        root = root connect = fleet.connect disconnect = fleet.disconnect
        ship_input = fn(kind: str, event: any) { if state.turret { state.turret.ship_input(kind, event) } }
        tick = fn(dt: f32) {
            fleet.tick(dt)
            state.look = state.look + dt
            if state.look < LOOK_SECONDS { return }
            state.look = 0.0
            fleet.update_visibility(visible_at)
        } }
}

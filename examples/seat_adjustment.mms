// Seat adjustment: a small driver can't see over a pickup's dashboard. Put the
// green README.md on the truck's seat and sit on it. The garage holds the
// truck, another up on jack stands, work benches, and the book on a rolling
// table with a note saying what to do. A door on the right leads down to a
// trench under both trucks, and a cabinet by it has rockets (one on each thigh
// flies, in XR). Through the glass door at the back is the control room, with
// buttons for the ceiling lights and the trench's red ones.
//
// So far the scene only sets this up: a rider still sits on the seat itself,
// wherever the book is.
//
//   cargo run --release -- load examples/seat_adjustment.mms
//   MITTENS_VIEW=desktop cargo run --release -- load examples/seat_adjustment.mms
// Two players: add MITTENS_MULTIPLAYER_ROLE=host, or =client with
// MITTENS_MULTIPLAYER_ADDR=<host ip>:7010 (not needed on the same machine), and
// MITTENS_MULTIPLAYER_NAME. You see each other, who sits where, and the trucks'
// doors, and either of you can take the book.
// Desktop: WASD and mouse look, V toggles camera, right click grabs, sits and
// stands up. XR: grips do. In the dock, Avatar has Flandre, who is small, and
// Humanoid sets any avatar's height. The truck on the ground drives: sit at the
// wheel, press its power button, then WASD (Space brakes) or the left stick.

import { multiplayer_player } from "../assets/components/multiplayer_player.mms"
import { require_leg_rockets_for_flight } from "../assets/components/characters/rocket_flight_equipment.mms"
import { repair_garage } from "../assets/components/rooms/repair_garage.mms"
import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
import { ship_input_controller } from "../assets/components/ship_input_controller.mms"
import { sta_ammo_cabinet, ROCKET_RESTOCK_SECONDS } from "../assets/components/sta_ammo_cabinet.mms"
import { jack_stand } from "../assets/components/vehicles/jack_stand.mms"
import { workbench, rolling_table, ROLLING_TABLE_HEIGHT } from "../assets/components/furniture/garage_benches.mms"
import { readme_book } from "../assets/components/props/readme_book.mms"
import { paper_note } from "../assets/components/props/paper_note.mms"

Clock.bpm(120.0)
BGC.rgba(0.0, 0.0, 0.0, 1.0)
AL.rgb(0.40, 0.41, 0.44)

let garage = repair_garage("seat_adjustment_garage")
garage.root

let player = multiplayer_player({ name = "seat_adjustment", spawn = [0.0, 0.02, 4.6], camera_far = 60.0 })
let xr_gamepad = query("#local_xr_locomotion")
if xr_gamepad { require_leg_rockets_for_flight(player.local.root, xr_gamepad) }

player.share({
    connect = fn(group: any, address: str) { garage.connect(player.socket, group, address, player.rank) }
    disconnect = garage.disconnect
})

// Against the right wall. Each player's rockets are their own for now.
T.position(6.25, 0.0, 1.4).rotation(0.0, -Math.pi / 2.0, 0.0) {
    sta_ammo_cabinet("garage_rocket_cabinet", { shelves = 2, fast = true, restock_seconds = ROCKET_RESTOCK_SECONDS })
}

// The trucks face the entranceway (-Z), brakes on.
let PARKED = [2.3, 0.0, -2.2]
let RAISED = [-2.9, 0.45, -2.2]
// The underside of a truck's chassis, above its wheels' feet.
let CHASSIS_UNDERSIDE = 0.40

let parked = pickup_truck([1.0, 0.86, 0.34], null, true, {
    vehicle_id = "garage_parked_pickup", socket = player.socket, rank = player.rank
})
T.position(PARKED[0], PARKED[1], PARKED[2]) { name = "seat_adjustment_truck" parked }
parked.query("#pickup_truck").set_control_input({ brake = true })
player.share(parked)

// The other one hangs there without gravity; the stands only look the part.
let raised = pickup_truck([0.55, 0.70, 0.88], null, false, {
    vehicle_id = "garage_raised_pickup", socket = player.socket, rank = player.rank
})
T.position(RAISED[0], RAISED[1], RAISED[2]) { name = "seat_adjustment_raised_truck" raised }
raised.set_control_input({ brake = true })
// Whoever sits in it can switch it on, but it stays on its stands.
let raised_truck = raised.query("#pickup_truck")
raised_truck.set_control_input = fn(input: any) { raised.set_control_input({ brake = true }) }
player.share(raised)
// Passes the keys and the stick to the truck being driven.
ship_input_controller(false, [], [], null)
for x in [-0.42, 0.42] {
    for z in [-0.75, 1.55] {
        T.position(RAISED[0] + x, 0.0, RAISED[2] + z) {
            jack_stand("jack_stand_" + x + "_" + z, RAISED[1] + CHASSIS_UNDERSIDE)
        }
    }
}

// Work benches along the left wall, fronts to the room.
for z in [-4.2, -1.2, 1.8] {
    T.position(-6.12, 0.0, z).rotation(0.0, Math.pi / 2.0, 0.0) { workbench("workbench_" + z, 2.6) }
}

// The table, near the parked truck's driver's door, clear of the trench's cover
// and a bit askew.
// The scope shares what's Replicated in it: the book.
let book = readme_book("readme_book")
let note = paper_note("readme_note", [0.20, 0.25], "Put the green\nbook on the\nseat in the\ntruck, then\nsit on it.", 13.0)
ReplicationScope {
    name = "seat_adjustment_shared"
    T.position(-0.25, 0.0, -0.38).rotation(0.0, 0.30, 0.0) {
        name = "seat_adjustment_table"
        rolling_table("rolling_table")
        T.position(0.20, ROLLING_TABLE_HEIGHT, 0.02).rotation(0.0, -0.12, 0.0) { book.root }
        T.position(-0.17, ROLLING_TABLE_HEIGHT, 0.05).rotation(0.0, 0.16, 0.0) { note }
    }
}

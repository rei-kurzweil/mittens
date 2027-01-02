// Seat adjustment: a small driver can't see over a pickup's dashboard. Put the
// green README.md on the truck's seat and sit on it. The garage holds the
// truck, another up on jack stands, work benches, and the book on a rolling
// cart (push it by walking into it) with a note saying what to do. A door on the right leads down to a
// trench under both trucks, which has a crate of weapons at its far end and a few
// slabs missing by the blue truck; the other way at the foot of the stairs, a tunnel
// leads to a room with more, all of which comes back. A cabinet by the door has
// rockets (one on each thigh flies, in XR). Through the glass door at the back is the control room, with
// buttons for the ceiling lights and the trench's red ones.
//
// The entranceway is open: outside is a parking lot with a cliff on one side and
// a chain-link fence round the rest. Only the side you're on is drawn, and both
// near the door (bright_doorway.mms). The pavement can be blown up. The fence is half real wires (toward the
// building) and half a texture, to compare.
//
// Anything loose on the seat lifts whoever sits down on it. What's let go in the
// cab, on a seat, the dash or the floor, rides with the truck. Point at the book
// to take it back, at the seat itself to sit.
//
//   cargo run --release -- load examples/seat_adjustment.mms
//   MITTENS_VIEW=desktop cargo run --release -- load examples/seat_adjustment.mms
// Two players: add MITTENS_MULTIPLAYER_ROLE=host, or =client with
// MITTENS_MULTIPLAYER_ADDR=<host ip>:7010 (not needed on the same machine), and
// MITTENS_MULTIPLAYER_NAME. You see each other, who sits where, and the trucks'
// doors, and either of you can take the book or push the cart.
// Desktop: WASD and mouse look, V toggles camera, right click grabs, sits and
// stands up. XR: grips grab, and B sits and gets up (or A: the dock's Input
// settings). In the dock, Avatar has Flandre, who is small, and Humanoid sets any
// avatar's height. The truck on the ground drives: sit at the wheel, press its
// power button, then WASD (Space brakes) or the left stick.

import { multiplayer_player } from "../assets/components/multiplayer_player.mms"
import { require_leg_rockets_for_flight } from "../assets/components/characters/rocket_flight_equipment.mms"
import { repair_garage, ENTRANCE } from "../assets/components/rooms/repair_garage.mms"
import { WELL } from "../assets/components/rooms/garage_pit.mms"
import { ground_surface } from "../assets/components/materials/ground_surfaces.mms"
import { garage_armory } from "../assets/components/rooms/garage_armory.mms"
import { garage_tunnel, STORE } from "../assets/components/rooms/garage_tunnel.mms"
import { bright_doorway, INSIDE_REACH } from "../assets/components/rooms/bright_doorway.mms"
import { garage_lot, FACILITY } from "../assets/components/rooms/garage_lot.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"
import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
import { ship_input_controller } from "../assets/components/ship_input_controller.mms"
import { sta_ammo_cabinet, ROCKET_RESTOCK_SECONDS } from "../assets/components/sta_ammo_cabinet.mms"
import { jack_stand } from "../assets/components/vehicles/jack_stand.mms"
import { workbench, ROLLING_TABLE_HEIGHT } from "../assets/components/furniture/garage_benches.mms"
import { rolling_cart } from "../assets/components/furniture/rolling_cart.mms"
import { readme_book } from "../assets/components/props/readme_book.mms"
import { paper_note } from "../assets/components/props/paper_note.mms"

Clock.bpm(120.0)
BGC.rgba(0.0, 0.0, 0.0, 1.0)
AL.rgb(0.40, 0.41, 0.44)

let garage = repair_garage("seat_adjustment_garage")
let lot = garage_lot("seat_adjustment_lot")

let player = multiplayer_player({ name = "seat_adjustment", spawn = [0.0, 0.02, 4.6], camera_far = 420.0 })
let xr_gamepad = query("#local_xr_locomotion")
if xr_gamepad { require_leg_rockets_for_flight(player.local.root, xr_gamepad) }

player.share({
    connect = fn(group: any, address: str) { garage.connect(player.socket, group, address, player.rank) }
    disconnect = garage.disconnect
})

// What's drawn from where. Zones of the viewer's: all of the garage but the strip
// by the entranceway, and everywhere round and over the building.
let OUT = 3.0
let DOOR_LOW = ENTRANCE.x - ENTRANCE.width / 2.0
let DOOR_HIGH = ENTRANCE.x + ENTRANCE.width / 2.0
let WIDE = 200.0
// The inside seen from the lot: a dim grey, darker than the building.
let SHADE = [0.34, 0.35, 0.37]
// Lower than this is underground, in the building and beside it.
let GROUND = -0.25
// In front of the door to the stairs, where you can see down them.
let DOORSTEP = { x = 5.4, z0 = 2.6, z1 = 4.9 }
let BEHIND = ENTRANCE.z + INSIDE_REACH
let entrance = bright_doorway({
    name = "seat_adjustment_entrance"
    x = ENTRANCE.x, z = ENTRANCE.z, width = ENTRANCE.width, height = ENTRANCE.height
    outside_reach = OUT
    inside_color = SHADE
    inside_boxes = [
        // All but the stairs, and what's under the floor (below).
        [-FACILITY.half, DOORSTEP.x, GROUND, 6.0, BEHIND, FACILITY.back],
        [DOORSTEP.x, WELL.x0, GROUND, 6.0, BEHIND, DOORSTEP.z0],
        [DOORSTEP.x, WELL.x0, GROUND, 6.0, DOORSTEP.z1, FACILITY.back],
        [-FACILITY.half, DOOR_LOW - INSIDE_REACH, -4.0, 6.0, ENTRANCE.z, ENTRANCE.z + INSIDE_REACH],
        [DOOR_HIGH + INSIDE_REACH, FACILITY.half, -4.0, 6.0, ENTRANCE.z, ENTRANCE.z + INSIDE_REACH],
    ]
    outside_boxes = [
        [-WIDE, WIDE, -4.0, WIDE, -WIDE, ENTRANCE.z - OUT],
        [-WIDE, DOOR_LOW - OUT, -4.0, WIDE, ENTRANCE.z - OUT, FACILITY.front],
        [DOOR_HIGH + OUT, WIDE, -4.0, WIDE, ENTRANCE.z - OUT, FACILITY.front],
        [-WIDE, WIDE, ENTRANCE.height + OUT, WIDE, ENTRANCE.z - OUT, WIDE],
        [-WIDE, -FACILITY.half, -4.0, WIDE, FACILITY.front, WIDE],
        [FACILITY.half, WIDE, GROUND, WIDE, FACILITY.front, WIDE],
        [-WIDE, WIDE, -4.0, WIDE, FACILITY.back, WIDE],
    ]
    viewer = fn() { return player.local.root.world_trs().translation }
    on_daylight = lot.set_daylight
})
entrance.root
entrance.inside.attach(garage.root)
// The tunnel and its room draw from the trench and the stairs, and not from the
// garage above.
let tunnel = garage_tunnel("seat_adjustment_tunnel", ground_surface("concrete", "middle"))
let below = entrance.inside_room("below", [
    [-FACILITY.half, STORE.x1 + 0.5, -4.0, GROUND, BEHIND, FACILITY.back],
    [WELL.x0, FACILITY.half, GROUND, 6.0, BEHIND, FACILITY.back],
    [DOORSTEP.x, WELL.x0, GROUND, 6.0, DOORSTEP.z0, DOORSTEP.z1],
])
below.attach(tunnel)
entrance.outside.attach(lot.root)
fall_respawn("seat_adjustment_fall_respawn", { min_x = -3.0, max_x = 3.0, min_z = -28.0, max_z = -12.0 }, 0.0, 6.0)

// What's been taken belongs to neither side of the entranceway: it can be put
// down outside.
let taken = T { name = "seat_adjustment_taken" }
taken
// Against the right wall. Each player's rockets are their own for now.
let cabinet = T.position(6.25, 0.0, 1.4).rotation(0.0, -Math.pi / 2.0, 0.0) {
    sta_ammo_cabinet("garage_rocket_cabinet", {
        shelves = 2, fast = true, restock_seconds = ROCKET_RESTOCK_SECONDS, loose = taken
    })
}
entrance.inside.attach(cabinet)
let armory = garage_armory({
    name = "garage_armory", socket = player.socket, rank = player.rank, mounts = player.mounts, loose = taken
})
entrance.inside.attach(armory.crate)
below.attach(armory.store)
let pointers = ["local_left_pointer", "local_right_pointer"]
if player.use_desktop { pointers = ["local_desktop_pointer"] }
for item in armory.shared {
    for pointer in pointers { item.bind_pointer(query("[name='" + pointer + "']")) }
    player.share(item)
}

// The trucks face the entranceway (-Z), brakes on. This one can drive outside, so
// it belongs to neither side.
let PARKED = [2.3, 0.0, -2.2]
let RAISED = [-2.9, 0.45, -2.2]
// The underside of a truck, over its origin: the cab's, and the bed's.
let CAB_UNDERSIDE = 0.525
let BED_UNDERSIDE = 0.536

let parked = pickup_truck([1.0, 0.86, 0.34], null, true, {
    vehicle_id = "garage_parked_pickup", socket = player.socket, rank = player.rank
})
T.position(PARKED[0], PARKED[1], PARKED[2]) {
    name = "seat_adjustment_truck"
    ReplicationScope { parked }
}
parked.query("#pickup_truck").set_control_input({ brake = true })
player.share(parked)

// The other one rests on its stands, and a blast can knock it off them.
let raised = pickup_truck([0.55, 0.70, 0.88], null, true, {
    vehicle_id = "garage_raised_pickup", socket = player.socket, rank = player.rank
})
let raised_spot = T.position(RAISED[0], RAISED[1], RAISED[2]) {
    name = "seat_adjustment_raised_truck"
    ReplicationScope { raised }
}
entrance.inside.attach(raised_spot)
raised.set_control_input({ brake = true })
// Whoever sits in it can switch it on, but it stays on its stands.
let raised_truck = raised.query("#pickup_truck")
raised_truck.set_control_input = fn(input: any) { raised.set_control_input({ brake = true }) }
player.share(raised)
// Passes the keys and the stick to the truck being driven, and the triggers to the
// weapons in hand.
ship_input_controller(false, armory.grips, armory.pistols, null)
// A truck's belly is round underneath to whatever it meets, so what really holds
// it up is a small plate under each end of it, out of sight between the stands.
let BELLY = 0.25
let PLATE = { half = 0.10, thick = 0.02 }
let furniture = T {
    name = "seat_adjustment_furniture"
    for z in [-0.70, 1.80] {
        T.position(RAISED[0], RAISED[1] + BELLY - PLATE.thick, RAISED[2] + z) {
            Zone.cube([PLATE.half, PLATE.thick, PLATE.half]) { Collidable.static().movement_only().friction(0.85) {} }
        }
    }
    for x in [-0.42, 0.42] {
        for stand in [[-0.75, CAB_UNDERSIDE], [1.55, BED_UNDERSIDE]] {
            T.position(RAISED[0] + x, 0.0, RAISED[2] + stand[0]) {
                jack_stand("jack_stand_" + x + "_" + stand[0], RAISED[1] + stand[1])
            }
        }
    }
    // Work benches along the left wall, fronts to the room.
    for z in [-4.2, -1.2, 1.8] {
        T.position(-6.12, 0.0, z).rotation(0.0, Math.pi / 2.0, 0.0) { workbench("workbench_" + z, 2.6) }
    }
}
entrance.inside.attach(furniture)

// The cart, near the parked truck's driver's door, clear of the trench's cover
// and a bit askew. Walk into it to push it; what's on it goes along.
// The scope shares what's Replicated in it: the cart and the book.
let book = readme_book("readme_book")
let note = paper_note("readme_note", [0.20, 0.25], "Put the green\nbook on the\nseat in the\ntruck, then\nsit on it.", 13.0)
let on_cart = T {
    T.position(0.20, ROLLING_TABLE_HEIGHT, 0.02).rotation(0.0, -0.12, 0.0) { book.root }
    T.position(-0.17, ROLLING_TABLE_HEIGHT, 0.05).rotation(0.0, 0.16, 0.0) { note }
}
let cart = rolling_cart("garage_cart", [-0.25, 0.0, -0.38], 0.30, on_cart)
ReplicationScope {
    name = "seat_adjustment_shared"
    cart
}

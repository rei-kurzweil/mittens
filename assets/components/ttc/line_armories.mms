import { f32, vec3 } from "types"
import { radio_tower_armory, EQUIPMENT_HIDE } from "../radio_tower_armory.mms"
import { radio_tower_rocket_cabinet } from "../radio_tower_rocket_cabinet.mms"
import { station_place } from "./station_place.mms"

// Line 1's weapon stops: at each of ARMORY_STATIONS, side by side against a
// platform wall, Radio Tower's weapon cabinet (one STA launcher, one plasma
// rifle, one machine gun, one machine pistol), its ammo cabinet (three magazines, three
// plasma cells) and its silver rocket cabinet, with one or two shields by
// them. Union's cabinets ride the train instead, in its middle car (Union
// keeps its shields): what's taken from them stays where it's put down, and
// guns put down in a car ride it on both machines. The guns, magazines and cells are shared and restock on both
// machines; rounds restock too, shot or used.
//
// They stand in the scene rather than in the station's room (a gun put down
// elsewhere would vanish with it) and stop drawing EQUIPMENT_HIDE away.
//
// options: line (ttc_line_1's result), socket, rank, stock
// (shared_ammo_stock: ammo takes 6 of its 36 slots per station), health,
// on_rocket(point), raiders ({ group }), mounts.
// Returns radio_tower_armory's result (its root holds everything) and
// shield_spots, for arena_shields.
type LineArmoriesOptions = {
    line: any
    socket: any
    rank: f32
    stock: any
    health: any
    on_rocket: any
    raiders: any
    mounts: any
}

// at: the row's middle, along the east wall (wall = "east": z) or the
// platform's +Z end wall (an island has no side wall: x).
let ARMORY_STATIONS = [
    // cabinets = false: only its shields (its cabinets are on the train).
    { id = "union" wall = "east" at = 22.5 shields = 2 cabinets = false },
    { id = "college" wall = "east" at = 14.0 shields = 1 },
    { id = "bloor_yonge" wall = "east" at = 16.5 shields = 2 },
    { id = "eglinton" wall = "end" at = 0.0 shields = 1 },
    { id = "finch" wall = "end" at = 0.0 shields = 2 }
]
// The cabinets' places along the row, and their middles' distances off the
// wall (their backs clear its skirting).
let WEAPONS_AT = -1.7
let AMMO_AT = 0.0
let ROCKETS_AT = 1.45
let CABINET_OUT = 0.41
let ROCKETS_OUT = 0.25
let SHIELDS_AT = [-3.1, 2.6]
let SHIELD_OUT = 0.8
let SHIELD_Y = 0.24
// Stations' end walls stand this far inside their length.
let END_WALL = 0.4
// The train's, in its car's frame: weapons and ammo side by side along the
// +X wall between the seat banks, rockets across the aisle.
let TRAIN_CAR = 1
let TRAIN_CABINET_X = 1.0
let TRAIN_WEAPONS_Z = -0.85
let TRAIN_AMMO_Z = 0.80
let TRAIN_ROCKETS_X = -1.18
// The cars' shared mount ids (shared_mounts), one each from here; clear of
// the players' equipment slots.
let CAR_MOUNTS = 2000

export fn line_armories(options: LineArmoriesOptions) -> any {
    let armory_spots = []
    let rocket_spots = []
    let shield_spots = []
    for place in ARMORY_STATIONS {
        let stop = null
        for one in options.line.stops { if one.id == place.id { stop = one } }
        let station = station_place(stop)
        // `along` the row and `out` from the wall, in the scene.
        fn spot(along: f32, out: f32, y: f32) -> vec3 {
            if place.wall == "end" { return station.point(place.at + along, y, stop.platform_half - END_WALL - out) }
            return station.point(stop.east_wall - out, y, place.at + along)
        }
        let yaw = station.yaw - Math.pi / 2.0
        if place.wall == "end" { yaw = station.yaw + Math.pi }
        if place["cabinets"] != false {
            let weapons = spot(WEAPONS_AT, CABINET_OUT, 0.0)
            let ammo = spot(AMMO_AT, CABINET_OUT, 0.0)
            armory_spots.push({ side = place.id x = weapons[0] y = 0.0 z = weapons[2] yaw = yaw ammo_x = ammo[0] ammo_z = ammo[2] })
            rocket_spots.push({ id = place.id at = spot(ROCKETS_AT, ROCKETS_OUT, 0.0) yaw = yaw })
        }
        for i in range(place.shields) { shield_spots.push(spot(SHIELDS_AT[i], SHIELD_OUT, SHIELD_Y)) }
    }
    // In the car's deck, so riders bump into them.
    let cars = options.line.train.parts
    let car = cars[TRAIN_CAR]
    armory_spots.push({ side = "train" parent = car.deck x = TRAIN_CABINET_X y = car.floor_top z = TRAIN_WEAPONS_Z yaw = -Math.pi / 2.0
        ammo_x = TRAIN_CABINET_X ammo_z = TRAIN_AMMO_Z })
    let armory = radio_tower_armory({ armory_spots = armory_spots guns_per_kind = 1 ammo_per_kind = 3 ammo_rockets = false security_rack = false },
        options.socket, options.rank, options.stock, options.health, options.on_rocket, options.raiders, options.mounts)
    for one in rocket_spots {
        let cabinet = radio_tower_rocket_cabinet("ttc_" + one.id + "_rocket_cabinet", one.at, one.yaw, EQUIPMENT_HIDE, null)
        armory.root.attach(cabinet.root)
    }
    let train_rockets = radio_tower_rocket_cabinet("ttc_train_rocket_cabinet", [TRAIN_ROCKETS_X, car.floor_top, 0.0], Math.pi / 2.0,
        EQUIPMENT_HIDE, armory.root)
    car.deck.attach(train_rockets.root)
    // A gun let go inside a car rides it on the peer's machine too. The car
    // itself has attached it by now (subway_car's hold).
    if options["mounts"] {
        for i in range(len(cars)) {
            let id = CAR_MOUNTS + i
            options.mounts.register(id, cars[i].hold)
            on(cars[i].hold, "ZoneDropped", fn(drop) {
                if drop.target.shared_mount_changed { drop.target.shared_mount_changed(id) }
            })
        }
    }
    armory.shield_spots = shield_spots
    return armory
}

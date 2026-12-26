import { f32, str } from "types"
import { mountable_turret } from "../mountable_turret.mms"
import { npc_action_window } from "../network/npc_replication.mms"

// A plasma turret (Sakura Simpler's truck's) in the front car, across from
// the engineer's console and facing out of the train through the gun port
// beside the front window. Drag the port's panel down to open it, and the
// window too (subway_car's front_opens); with the port shut its bolts hit
// the panel. The bolts keep the train's speed.
//
// options: name, car (subway_car's result, built with front_opens), socket,
// can_fire(user), on_hit(hit).
// Returns { ship_input(kind, event), connect(group, address), disconnect() };
// it attaches itself to the car.
type CabTurretOptions = { name: str, car: any, socket: any, can_fire: any, on_hit: any }

// The gun's pivot is 0.40 ahead of the turret's middle and its muzzle 0.61
// ahead of that: just short of the port's panel, clear of its grip.
let FROM_FRONT = 1.14
let HIDE = 38.0
let NOWHERE = [0.0, 0.0, 0.0]
let UNTURNED = [0.0, 0.0, 0.0, 1.0]
// While a panel is dragged the peer hears of each step this large.
let STEP = 0.1

export fn cab_turret(options: CabTurretOptions) -> any {
    let car = options.car
    let turret = mountable_turret(options.name, {
        socket = options.socket channel = options.name separate_footing = true gun = "plasma"
        left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
        can_fire = options.can_fire on_hit = options.on_hit
    })
    let turret_root = turret.root
    let turret_footing = turret.footing
    let x = car.front.port_x
    let z = car.length / 2.0 - FROM_FRONT
    // The turret fires along its -Z: turned to the car's +Z.
    let spot = T.position(x, car.floor_top, z).rotation(0.0, Math.pi, 0.0) {
        name = options.name + "_spot"
        LOD.hysteresis(1.0) {
            turret_root
            LOD.level(HIDE) {}
        }
    }
    car.root.attach(spot)
    let footing_spot = T.position(x, car.floor_top, z).rotation(0.0, Math.pi, 0.0) { turret_footing }
    car.deck.attach(footing_spot)

    // The panels, by index, as the peer slides them.
    let panels = [car.front.window, car.front.port]
    let sent = [0.0, 0.0]
    let events = null
    if options["socket"] {
        events = npc_action_window({ socket = options.socket name = options.name + ".panels"
            apply = fn(sequence, index, open, position, rotation) {
                sent[index] = open
                panels[index].set_open(open)
            } })
    }
    fn tell(index: f32, open: f32) {
        sent[index] = open
        if events { events.push(index, open, NOWHERE, UNTURNED) }
    }
    car.front.on_open(fn(index: f32, open: f32, done: bool) {
        if done || Math.abs(open - sent[index]) >= STEP { tell(index, open) }
    })
    return { ship_input = turret.ship_input
        connect = fn(group: any, address: any) {
            turret.connect(group, address)
            if events {
                events.connect(group, address)
                // Each tells the other of its open ones.
                for i in range(len(panels)) { if panels[i].open() > 0.0 { tell(i, panels[i].open()) } }
            }
        }
        disconnect = fn() {
            turret.disconnect()
            if events { events.disconnect() }
        } }
}

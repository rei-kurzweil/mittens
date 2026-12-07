import { anime_surface } from "../materials/anime_surface.mms"
import { cable_parts, cable_piece } from "../cable_run.mms"

// What sits on and under the control room's desk at each monitor: a mini
// PC under the screen's left side, a floor outlet under the desk with two
// power cords up through a grommet (one to the PC, one to the monitor's
// neck), and a video cable from the PC's back to the monitor's back. With
// keyboard_z, a cable from the keyboard's back to the PC's right side; with
// peripheral_x too, one from the attack switch's back (peripheral_x right
// of the monitor, level with the keyboard), behind the monitor's foot.
//
// The PC is a black block like a book on its spine (narrow along X, long
// toward the wall), corrugated along the back half of its sides; on its
// front, two glowing LEDs left of two ports. The headset's plug goes in the
// top port (sockets[i], placed by the room).
//
// Every station's pieces share five combined meshes: bodies (with the
// outlets and grommets), ports, power LEDs, activity LEDs, cables.
//
// options: name; stations (each monitor's X); desk_height; back (the wall's
// Z); monitor_z (the monitors' stand Z); keyboard_z (optional, the
// keyboards' centre Z); peripheral_x (optional, the attack switch's X from
// its monitor).
// Returns { root, sockets (a spot at each PC's top port, facing +Z) }.
let PC = [0.07, 0.10, 0.30]
let BODY = [0.08, 0.08, 0.09]
let PORT = [0.01, 0.01, 0.012]
let POWER_LED = [0.25, 1.0, 0.45]
let ACTIVITY_LED = [1.0, 0.65, 0.15]
let CABLE = [0.05, 0.05, 0.055]
let CABLE_RADIUS = 0.004
let BEND = 0.015

fn block(b, color) {
    return T.position(b.position[0], b.position[1], b.position[2]).scale(b.size[0], b.size[1], b.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) Raycastable.disabled() }
    }
}
fn led(b, color) {
    return T.position(b.position[0], b.position[1], b.position[2]).scale(b.size[0], b.size[1], b.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) EM.on().intensity(1.5) Raycastable.disabled() }
    }
}
fn ring(r) {
    return T.position(r.position[0], r.position[1], r.position[2]) {
        R.partial_torus(0.022, 0.004, 0.0, 6.28, 16, 6) { C.rgba(BODY[0], BODY[1], BODY[2], 1.0) Raycastable.disabled() }
    }
}

export fn desk_hardware(options) {
    let name = "desk_hardware"
    if options["name"] != null { name = options.name }
    let d = options.desk_height
    let back = options.back
    let zm = options.monitor_z
    let material = anime_surface()
    let bodies = []
    let rings = []
    let ports = []
    let power_leds = []
    let activity_leds = []
    let cables = []
    let connectors = []
    let sockets = []
    for i in range(len(options.stations)) {
        let xm = options.stations[i]
        // The PC under the screen's left half, its front 10 cm before the
        // screen, standing on the desk.
        let xp = xm - 0.5
        let zp = zm - 0.05
        let front = zp + PC[2] / 2.0
        let rear = zp - PC[2] / 2.0
        bodies.push({ position = [xp, d + PC[1] / 2.0, zp] size = PC })
        // Ribs down both sides of the back half.
        for k in range(8) {
            let z = zp - 0.01 - k * 0.018
            bodies.push({ position = [xp - PC[0] / 2.0 - 0.0015, d + PC[1] / 2.0, z] size = [0.003, 0.08, 0.008] })
            bodies.push({ position = [xp + PC[0] / 2.0 + 0.0015, d + PC[1] / 2.0, z] size = [0.003, 0.08, 0.008] })
        }
        // Two ports, an LED left of each.
        for j in range(2) {
            let y = d + 0.075 - j * 0.025
            ports.push({ position = [xp + 0.01, y, front + 0.001] size = [0.03, 0.012, 0.002] })
        }
        power_leds.push({ position = [xp - 0.022, d + 0.075, front + 0.001] size = [0.012, 0.004, 0.002] })
        activity_leds.push({ position = [xp - 0.022, d + 0.05, front + 0.001] size = [0.012, 0.004, 0.002] })
        let socket = T.position(xp + 0.01, d + 0.075, front) { name = name + "_socket_" + i }
        sockets.push(socket)

        // The outlet on the floor against the wall, its grommet in the desk
        // above it.
        let xo = xm - 0.62
        let zc = back + 0.06
        bodies.push({ position = [xo, 0.02, zc] size = [0.07, 0.04, 0.05] })
        rings.push({ position = [xo, d + 0.002, zc] })
        // Power to the PC's back, power to the monitor's neck, video from
        // the PC's back to the monitor's back.
        let runs = [
            [[xo - 0.012, 0.03, zc], [xo - 0.012, d + 0.07, zc], [xp - 0.02, d + 0.07, zc], [xp - 0.02, d + 0.07, rear]],
            [[xo + 0.012, 0.03, zc], [xo + 0.012, d + 0.006, zc], [xm, d + 0.006, zc], [xm, d + 0.006, back + 0.15], [xm, d + 0.06, back + 0.15], [xm, d + 0.06, zm - 0.035]],
            [[xp + 0.012, d + 0.05, rear], [xp + 0.012, d + 0.05, zm - 0.26], [xp + 0.012, d + 0.25, zm - 0.26], [xm - 0.3, d + 0.25, zm - 0.26], [xm - 0.3, d + 0.25, zm - 0.0225]],
        ]
        // Along the desk top, the keyboard's left of the monitor's foot
        // (0.55 m wide), the switch's behind it, both into the PC's right side.
        let side = xp + PC[0] / 2.0 - 0.003
        let lying = d + CABLE_RADIUS + 0.002
        let keyboard_z = options["keyboard_z"]
        if keyboard_z != null {
            let keyboard_back = keyboard_z - 0.055
            runs.push([[xm - 0.30, lying, keyboard_back], [xm - 0.30, lying, zp], [side, lying, zp]])
            if options["peripheral_x"] != null {
                let xs = xm + options.peripheral_x
                let behind_foot = zm - 0.13
                runs.push([[xs, lying, keyboard_z - 0.07], [xs, lying, behind_foot], [side, lying, behind_foot]])
            }
        }
        for run in runs {
            for part in cable_parts(run, CABLE_RADIUS, BEND) { cables.push(part) }
        }
        connectors.push({ position = [xp - 0.02, d + 0.07, rear - 0.006] size = [0.014, 0.014, 0.012] })
        connectors.push({ position = [xp + 0.012, d + 0.05, rear - 0.006] size = [0.02, 0.01, 0.012] })
        connectors.push({ position = [xm - 0.3, d + 0.25, zm - 0.0285] size = [0.02, 0.01, 0.012] })
    }
    let root = T {
        name = name
        CombineMesh {
            name = name + "_bodies"
            material
            for b in bodies { block(b, BODY) }
            for r in rings { ring(r) }
        }
        CombineMesh {
            name = name + "_ports"
            material
            for b in ports { block(b, PORT) }
        }
        CombineMesh {
            name = name + "_power_leds"
            material
            for b in power_leds { led(b, POWER_LED) }
        }
        CombineMesh {
            name = name + "_activity_leds"
            material
            for b in activity_leds { led(b, ACTIVITY_LED) }
        }
        CombineMesh {
            name = name + "_cables"
            material
            for part in cables { cable_piece(part, CABLE) }
            for b in connectors { block(b, CABLE) }
        }
    }
    for socket in sockets { root.attach(socket) }
    return { root = root sockets = sockets }
}

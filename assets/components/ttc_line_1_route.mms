import { f32 } from "types"
import { subway_station_platform, subway_station_section, SUBWAY_SECTION, STATION_PLATFORM_WIDTH } from "./subway_station_platform.mms"
import { subway_station_flare, flare_x, flare_slope, FLARE_LENGTH } from "./subway_station_flare.mms"
import { subway_tunnel_bend } from "./subway_tunnel.mms"
import { subway_line_tunnel } from "./subway_line_tunnel.mms"
import { subway_car } from "./trains/subway_car.mms"
import { train_engine_lights } from "./ttc/train_engine_lights.mms"

// TTC Line 1 blocked out underground (examples/ttc_line_1.mms). Union is a
// full-length station at the origin, its tracks along local Z. From each
// end the line swings round a big quarter circle to run the same way
// (local +X, "north"), the U Line 1 makes under downtown:
//   - left (the -Z end): LEFT_PIECES straight tunnel pieces, then a
//     station (St Andrew, for now), then a short stub to a wall;
//   - right (the +Z end): the Yonge side, King to Finch in order, a
//     GAP_LENGTH tunnel piece before each station, then a stub to a wall.
// Each station has its real kind of platforms (STATION_LAYOUTS: side,
// island, spanish at Sheppard-Yonge, centre_track at Davisville, divided
// at Union and North York Centre). A station wider than the tunnel has a
// flare at each end (subway_station_flare.mms) where its tracks spread
// apart; side-platform stations need none. Stations after Union are
// STATION_SCALE as long, until they're modelled on the real ones. Every
// station (with its flares), bend piece and tunnel piece is a Room in one
// RoomGraph (only rooms within LOAD_DISTANCE links of yours are drawn; the
// Room depth graphics setting shifts that). A graph holds at most 64
// rooms; this line has 56.
//
// A train (three cars) waits up the north tunnel, rolls into Union after
// TRAIN_DELAY seconds, stops at the east platform, opens its doors on the
// sides allowed, chimes and closes them before leaving, heads back out and
// comes in again. Door sides are the cars' own: right is a car's +X side
// (Union's east platform), left its -X side; train.set_door_sides(left,
// right) changes them at any time. With a socket, two players see the same
// train: the host (host true, the default) runs it and sends where it is,
// the peer follows; call train.connect(group, address) when the peer
// joins, train.disconnect() when they leave, and train.tick(dt) each frame.
// Returns { root, graph, union_room, union_east_wall (x of Union's east
// back wall), train }.
type TtcLine1Options = { name: str, socket?: any, host?: bool }

export let UNION_LENGTH: f32 = 150.0
let UNION_LAYOUT = "divided"
let STATION_SCALE = 0.6
let BEND_RADIUS = 90.0
let PIECE = 40.0
let LEFT_PIECES = 12
let GAP_LENGTH = 60.0
let END_STUB = 20.0
let LOAD_DISTANCE = 2
// [label, id (in component names), layout], south to north.
let NORTH_STATIONS = [
    ["King", "king", "side"], ["Queen", "queen", "side"], ["TMU", "tmu", "side"],
    ["College", "college", "side"], ["Wellesley", "wellesley", "side"],
    ["Bloor-Yonge", "bloor_yonge", "side"], ["Rosedale", "rosedale", "side"],
    ["Summerhill", "summerhill", "side"], ["St Clair", "st_clair", "side"],
    ["Davisville", "davisville", "centre_track"], ["Eglinton", "eglinton", "island"],
    ["Lawrence", "lawrence", "island"], ["York Mills", "york_mills", "island"],
    ["Sheppard-Yonge", "sheppard_yonge", "spanish"], ["North York Centre", "north_york_centre", "divided"],
    ["Finch", "finch", "island"]
]
let TRAIN_CARS = 3
let CAR_GAP = 0.6
let TRAIN_DELAY = 10.0
let TRAIN_DWELL = 25.0
let TRAIN_SPEED = 14.0
let TRAIN_ACCEL = 1.0
let TRAIN_BRAKE = 1.2
// Where the train waits: this far up the north run past the bend.
let TRAIN_WAIT = 160.0
// The destination signs' height on a car end (between its window and roof).
let SIGN_Y = 3.1
// Doors: the chime plays DOOR_CHIME_LEAD seconds before the train leaves a
// station; DOOR_CLOSE_AFTER seconds into it the doors start closing, taking
// DOOR_TIME (they open as long on arrival).
let DOOR_CHIME = "assets/audio/vehicle/ttc_subway_door_closing.wav"
let DOOR_CHIME_LEAD = 5.0
let DOOR_CLOSE_AFTER = 3.0
let DOOR_TIME = 1.75

// A station's flare length: none where its tracks and opening are the
// tunnel's (side platforms).
fn flare_length(section: any) -> f32 {
    let s = SUBWAY_SECTION
    let opening = Math.max(-section.opening[0], section.opening[1])
    if opening > s.trackway_half + 0.01 || section.track_x > s.track_x + 0.01 { return FLARE_LENGTH }
    return 0.0
}

export fn ttc_line_1(options: TtcLine1Options) -> any {
    let name = options.name
    let s = SUBWAY_SECTION
    let w = s.trackway_half
    let station_length = UNION_LENGTH * STATION_SCALE
    let root = T { name = name }
    let graph = RoomGraph.load_distance(LOAD_DISTANCE).min_load_distance(1) { name = name + "_rooms" }
    root.attach(graph)
    let chain = { previous = null }

    // A room round `contents` (placed in `frame`), its region the box
    // [centre, half size, yaw] in that frame, linked after the last one.
    fn add_room(frame: any, id: str, label: str, contents: any, region: any) -> any {
        let zone = Zone.cube(region[1]) { name = name + "_" + id + "_zone" }
        let spot = T.position(region[0][0], region[0][1], region[0][2]).rotation(0.0, region[2], 0.0) { zone }
        frame.attach(spot)
        let room = Room.region(zone).label(label) { name = name + "_" + id + "_room" }
        frame.attach(room)
        room.attach(contents)
        if chain.previous { graph.link(chain.previous, room) }
        chain.previous = room
        return room
    }

    // A station from z along the frame's +Z: a flare (if it needs them),
    // the platforms, a flare. One room. Returns { room, length } (length
    // with the flares).
    fn station(frame: any, id: str, label: str, layout: str, length: f32, z: f32) -> any {
        // Union (where you start) keeps square tiles; the rest are brick.
        let tiles = "brick"
        if id == "union" { tiles = "square" }
        let built = subway_station_platform({ name = name + "_" + id + "_station" label = label length = length wall_tiles = tiles layout = layout })
        let section = built.section
        let flare = flare_length(section)
        let total = length + 2.0 * flare
        let unit = T.position(0.0, 0.0, z + total / 2.0) { built.root }
        if flare > 0.0 {
            let opening = Math.max(-section.opening[0], section.opening[1])
            for end in [-1.0, 1.0] {
                let piece = subway_station_flare({ name = name + "_" + id + "_flare_" + end length = flare opening_half = opening track_x = section.track_x })
                // Each runs from the tunnel's end in to the platforms: the
                // north one turned round.
                let yaw = 0.0
                if end > 0.0 { yaw = Math.pi }
                let spot = T.position(0.0, 0.0, end * total / 2.0).rotation(0.0, yaw, 0.0) { piece.root }
                unit.attach(spot)
            }
        }
        // Out to the side walls and up to the ceiling over the tracks.
        let half_width = Math.max(-section.left, section.right) + s.wall + 1.0
        let room = add_room(frame, id, label, unit, [[0.0, 1.5, z + total / 2.0], [half_width, 3.5, total / 2.0], 0.0])
        return { room = room length = total section = section }
    }

    fn tunnel(frame: any, id: str, length: f32, z: f32, side: f32, end_wall: bool) -> any {
        let piece = subway_line_tunnel({ name = name + "_" + id length = length alcove_side = side end_wall = end_wall })
        let placed = T.position(0.0, 0.0, z) { piece.root }
        let r = piece.region
        return add_room(frame, id, "Tunnel", placed, [[r[0][0], r[0][1], r[0][2] + z], r[1], 0.0])
    }

    // A quarter bend from `frame`'s origin along +Z, each piece a room.
    // Returns { built, rooms }.
    fn bend(frame: any, id: str, turn: str) -> any {
        let built = subway_tunnel_bend({ name = name + "_" + id radius = BEND_RADIUS turn = turn })
        frame.attach(built.root)
        let rooms = []
        for i in range(len(built.segments)) {
            let piece = built.segments[i]
            rooms.push(add_room(built.root, id + "_" + i, "Tunnel", piece.root,
                [piece.center, [w + s.wall + 1.0, 3.5, piece.half_length + 0.5], piece.yaw]))
        }
        return { built = built rooms = rooms }
    }

    // The run after a bend: a frame at its exit, local +Z along the run.
    fn run_frame(bend_frame: any, built: any, label: str) -> any {
        let frame = T.position(built.exit.position[0], 0.0, built.exit.position[2]).rotation(0.0, built.exit.yaw, 0.0) {
            name = name + "_" + label
        }
        bend_frame.attach(frame)
        return frame
    }

    // Union with its flares, centred on the origin: the bends start this
    // far either side.
    let union_section = subway_station_section(UNION_LAYOUT, STATION_PLATFORM_WIDTH)
    let union_flare = flare_length(union_section)
    let union_half = UNION_LENGTH / 2.0 + union_flare

    // Left: from Union's -Z end (turned half round, so +Z points out of it),
    // turning toward Union's +X.
    let left = T.position(0.0, 0.0, -union_half).rotation(0.0, Math.pi, 0.0) { name = name + "_left" }
    root.attach(left)
    // Union in the middle of the chain: the left side links into it from
    // the far end inwards, so build the left chain first, then Union.
    let left_bend = bend(left, "left_bend", "left")
    let left_run = run_frame(left, left_bend.built, "left_run")
    let z = 0.0
    for i in range(LEFT_PIECES) {
        let side = 1.0
        if i % 2 == 1 { side = -1.0 }
        tunnel(left_run, "left_tunnel_" + i, PIECE, z, side, false)
        z = z + PIECE
    }
    z = z + station(left_run, "st_andrew", "St Andrew", "side", station_length, z).length
    tunnel(left_run, "left_end", END_STUB, z, 1.0, true)

    // Union joins the left bend's first piece; the right side chains on
    // from Union.
    chain.previous = null
    let union = station(root, "union", "Union", UNION_LAYOUT, UNION_LENGTH, -union_half)
    graph.link(union.room, left_bend.rooms[0])

    // Right: from Union's +Z end, turning toward +X, then north.
    let right = T.position(0.0, 0.0, union_half) { name = name + "_right" }
    root.attach(right)
    let right_bend = bend(right, "right_bend", "right")
    let north = run_frame(right, right_bend.built, "north_run")
    z = 0.0
    for k in range(len(NORTH_STATIONS)) {
        let side = 1.0
        if k % 2 == 1 { side = -1.0 }
        tunnel(north, "north_tunnel_" + k, GAP_LENGTH, z, side, false)
        z = z + GAP_LENGTH
        let one = NORTH_STATIONS[k]
        z = z + station(north, one[1], one[0], one[2], station_length, z).length
    }
    tunnel(north, "north_end", END_STUB, z, 1.0, true)

    // The train runs Union's east track (its outer track on +X).
    let union_track = { half = UNION_LENGTH / 2.0 flare = union_flare track_x = union_section.track_x }
    let host = options.host != false
    let train = line_1_train(name, root, union_track, options.socket, host)
    return { root = root graph = graph union_room = union.room union_east_wall = union_section.right train = train }
}

// The train's track: Union's +X track (union.track_x out, straight for
// union.half either side of the middle), its flare in to the tunnel's
// track (SUBWAY_SECTION.track_x), round the right bend on its inner track
// and up the north run. d is the distance from the middle of Union's
// platform outwards (along Union's length through the flare, near enough);
// returns [x, z, yaw] in Union's frame.
fn line_point(d: f32, union: any) -> vec3 {
    let x = SUBWAY_SECTION.track_x
    let half = union.half
    let flare = union.flare
    let start = half + flare
    let r = BEND_RADIUS - x
    let arc = r * Math.pi / 2.0
    if d < half { return [union.track_x, d, 0.0] }
    if d < start {
        let along = d - half
        return [flare_x(union.track_x, x, along, flare), d, Math.atan2(flare_slope(union.track_x, x, along, flare), 1.0)]
    }
    if d < start + arc {
        let b = Math.pi + (d - start) / r
        return [BEND_RADIUS + r * Math.cos(b), start - r * Math.sin(b), Math.atan2(-Math.sin(b), -Math.cos(b))]
    }
    return [BEND_RADIUS + (d - start - arc), start + r, Math.pi / 2.0]
}

fn line_1_train(name: str, parent: any, union: any, socket: any, host: bool) -> any {
    let x = SUBWAY_SECTION.track_x
    let r = BEND_RADIUS - x
    let wait_at = union.half + union.flare + r * Math.pi / 2.0 + TRAIN_WAIT
    let cars = []
    let car_parts = []
    let spacing = 0.0
    let root = T { name = name + "_train" }
    parent.attach(root)
    let signs = []
    let chimes = []
    for i in range(TRAIN_CARS) {
        let car = subway_car({ name = name + "_train_car_" + i doors = true })
        spacing = car.length + CAR_GAP
        root.attach(car.root)
        cars.push(car.root)
        car_parts.push(car)
        // Each car chimes from its middle, up by the ceiling.
        let chime = AudioClip.wav(DOOR_CHIME) { name = name + "_train_chime_" + i }
        let chime_spot = T.position(0.0, 3.0, 0.0) { AudioOutput { chime } }
        car.root.attach(chime_spot)
        chimes.push(chime)
        // The train's two outer ends: the first car's -Z end (towards Union,
        // its front coming in) and the last car's +Z end. Cars face +Z
        // outbound (line_point's yaw), so the first car's end is turned round.
        let outer = 0.0
        if i == 0 { outer = -1.0 }
        if i == TRAIN_CARS - 1 { outer = 1.0 }
        if outer != 0.0 {
            let sign = train_engine_lights({ name = name + "_train_sign_" + i destination = "1 Vaughan" })
            let yaw = 0.0
            if outer < 0.0 { yaw = Math.pi }
            let spot = T.position(0.0, SIGN_Y, outer * (car.length / 2.0 + 0.005)).rotation(0.0, yaw, 0.0) { sign.root }
            car.root.attach(spot)
            signs.push(sign)
        }
    }
    // Southbound into Union the train goes on round to Vaughan; heading
    // back up the Yonge side, to Finch.
    fn destination(target: f32) {
        let text = "1 Finch"
        if target == 0.0 { text = "1 Vaughan" }
        for sign in signs { sign.set_destination(text) }
    }
    // d: the train's middle along line_point; it waits up the line, comes
    // in, dwells, goes back out.
    let state = { d = wait_at speed = 0.0 phase = "waiting" timer = TRAIN_DELAY target = 0.0 chimed = false }
    // Which sides' doors open at a stop, and how open they are now (0 to 1,
    // moving `doors.direction` per DOOR_TIME).
    let doors = { left = false right = true open = 0.0 direction = 0.0 }
    // Two players: the host runs the train and sends its state (every
    // 0.1 s, and at once when it changes phase or its doors move); the peer
    // follows, carrying on between samples.
    let net = { host = host out = null following = false elapsed = 0.0 urgent = false }
    let kind = { d: f32, speed: f32, phase: f32, timer: f32, target: f32, open: f32, direction: f32, chimed: f32 }
    fn show_doors() {
        let left = 0.0
        let right = 0.0
        if doors.left { left = doors.open }
        if doors.right { right = doors.open }
        for car in car_parts {
            car.set_doors(-1.0, left)
            car.set_doors(1.0, right)
        }
    }
    fn set_door_sides(left: bool, right: bool) {
        doors.left = left
        doors.right = right
        show_doors()
    }
    fn place() {
        for i in range(TRAIN_CARS) {
            let at = line_point(state.d + (i - (TRAIN_CARS - 1) / 2.0) * spacing, union)
            cars[i].update_transform([at[0], SUBWAY_SECTION.rail_y, at[1]], [0.0, at[2], 0.0], [1.0, 1.0, 1.0])
        }
    }
    fn chime() {
        state.chimed = true
        for clip in chimes { clip.play() }
    }
    place()
    on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        if doors.direction != 0.0 {
            doors.open = Math.clamp(doors.open + doors.direction * dt / DOOR_TIME, 0.0, 1.0)
            if doors.open == 0.0 || doors.open == 1.0 { doors.direction = 0.0 }
            show_doors()
        }
        // Following the host: carry on toward its target between samples.
        if net.following {
            if state.phase == "moving" {
                let ahead = Math.abs(state.target - state.d)
                let stepped = Math.min(state.speed * dt, ahead)
                if state.target < state.d { state.d = state.d - stepped } else { state.d = state.d + stepped }
                place()
            }
            return
        }
        if state.phase == "waiting" || state.phase == "dwell" {
            state.timer = state.timer - dt
            // At a station: chime, then close the doors, then leave.
            if state.phase == "dwell" {
                if !state.chimed && state.timer <= DOOR_CHIME_LEAD {
                    chime()
                    net.urgent = true
                }
                if state.chimed && state.timer <= DOOR_CHIME_LEAD - DOOR_CLOSE_AFTER && doors.open > 0.0 && doors.direction == 0.0 {
                    doors.direction = -1.0
                    net.urgent = true
                }
            }
            if state.timer > 0.0 { return }
            if state.phase == "waiting" { state.target = 0.0 } else { state.target = wait_at }
            destination(state.target)
            state.phase = "moving"
            state.speed = 0.0
            net.urgent = true
            return
        }
        let remaining = Math.abs(state.target - state.d)
        // Speed up to TRAIN_SPEED, braking in time to stop on the target.
        let braking = Math.sqrt(2.0 * TRAIN_BRAKE * remaining)
        state.speed = Math.min(Math.min(state.speed + TRAIN_ACCEL * dt, TRAIN_SPEED), braking)
        let step = Math.min(state.speed * dt, remaining)
        if state.target < state.d { state.d = state.d - step } else { state.d = state.d + step }
        if remaining - step <= 0.01 {
            state.d = state.target
            state.speed = 0.0
            if state.target == 0.0 {
                state.phase = "dwell"
                state.timer = TRAIN_DWELL
                state.chimed = false
                doors.direction = 1.0
            } else {
                state.phase = "waiting"
                state.timer = TRAIN_DWELL
            }
            net.urgent = true
        }
        place()
    })

    fn send() {
        if !net.out || !net.out.ready() { return }
        let phase = 0.0
        if state.phase == "moving" { phase = 1.0 }
        if state.phase == "dwell" { phase = 2.0 }
        let chimed = 0.0
        if state.chimed { chimed = 1.0 }
        net.out.write({ d = state.d speed = state.speed phase = phase timer = state.timer target = state.target
            open = doors.open direction = doors.direction chimed = chimed })
        net.urgent = false
    }
    fn connect(group: any, address: any) {
        if !socket { return }
        if net.host {
            net.out = socket.publish(name + ".train").to(address).type(kind)
            group.attach(net.out)
            net.urgent = true
            return
        }
        let incoming = socket.subscribe(name + ".train").from(address).type(kind)
        group.attach(incoming)
        net.following = true
        on(incoming, "UdpSample", fn(sample) {
            if !net.following { return }
            let value = sample.value
            if value.target != state.target { destination(value.target) }
            state.d = value.d
            state.speed = value.speed
            state.timer = value.timer
            state.target = value.target
            state.phase = "waiting"
            if value.phase > 0.5 { state.phase = "moving" }
            if value.phase > 1.5 { state.phase = "dwell" }
            // The host's chime, here too.
            let chimed = value.chimed > 0.5
            if chimed && !state.chimed { chime() }
            state.chimed = chimed
            doors.open = value.open
            doors.direction = value.direction
            show_doors()
            place()
        })
    }
    fn disconnect() {
        net.out = null
        // Alone again: run it from where it is.
        net.following = false
    }
    fn tick(dt: f32) {
        if !net.out { return }
        net.elapsed = net.elapsed + dt
        if net.urgent || net.elapsed >= 0.1 {
            net.elapsed = 0.0
            send()
        }
    }
    return { root = root cars = cars set_door_sides = set_door_sides doors = doors
        connect = connect disconnect = disconnect tick = tick }
}

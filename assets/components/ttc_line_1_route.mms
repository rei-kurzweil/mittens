import { subway_station_platform, SUBWAY_SECTION } from "./subway_station_platform.mms"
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
//   - right (the +Z end): NORTH_RUN times as far, with King to Eglinton
//     spaced along it and GAP_PIECES tunnel pieces between stations, then
//     a stub to a wall.
// Stations after Union are STATION_SCALE as long, until they're modelled
// on the real ones. Every station, bend piece and tunnel piece is a Room
// in one RoomGraph (only rooms within LOAD_DISTANCE links of yours are
// drawn; the Room depth graphics setting shifts that).
//
// A train (three cars) waits up the north tunnel, rolls into Union after
// TRAIN_DELAY seconds, stops at the platform, opens its doors on the sides
// allowed, chimes and closes them before leaving, heads back out and comes
// in again. Door sides are the cars' own: right is a car's +X side (the
// east platform at Union), left its -X side; train.set_door_sides(left,
// right) changes them at any time.
// Returns { root, graph, union_room, train }.
type TtcLine1Options = { name: str }

export let UNION_LENGTH: f32 = 150.0
let STATION_SCALE = 0.6
let BEND_RADIUS = 90.0
let PIECE = 40.0
let LEFT_PIECES = 12
let NORTH_RUN = 5.0
let GAP_PIECES = 3
let END_STUB = 20.0
let LOAD_DISTANCE = 2
// [label, id] (ids go in component names).
let NORTH_STATIONS = [
    ["King", "king"], ["Queen", "queen"], ["Dundas", "dundas"], ["College", "college"],
    ["Wellesley", "wellesley"], ["Sherbourne", "sherbourne"], ["Rosedale", "rosedale"],
    ["St Clair", "st_clair"], ["Eglinton", "eglinton"]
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

    fn station(frame: any, id: str, label: str, length: f32, z: f32) -> any {
        // Union (where you start) keeps square tiles; the rest are brick.
        let tiles = "brick"
        if id == "union" { tiles = "square" }
        let built = subway_station_platform({ name = name + "_" + id + "_station" label = label length = length wall_tiles = tiles })
        let placed = T.position(0.0, 0.0, z + length / 2.0) { built.root }
        // Out to the back walls and up to the ceiling over the tracks.
        return add_room(frame, id, label, placed, [[0.0, 1.5, z + length / 2.0], [w + 7.0, 3.5, length / 2.0], 0.0])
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

    // Left: from Union's -Z end (turned half round, so +Z points out of it),
    // turning toward Union's +X.
    let left = T.position(0.0, 0.0, -UNION_LENGTH / 2.0).rotation(0.0, Math.pi, 0.0) { name = name + "_left" }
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
    station(left_run, "st_andrew", "St Andrew", station_length, z)
    z = z + station_length
    tunnel(left_run, "left_end", END_STUB, z, 1.0, true)

    // Union joins the left bend's first piece; the right side chains on
    // from Union.
    chain.previous = null
    let union = station(root, "union", "Union", UNION_LENGTH, -UNION_LENGTH / 2.0)
    graph.link(union, left_bend.rooms[0])

    // Right: from Union's +Z end, turning toward +X, then north.
    let right = T.position(0.0, 0.0, UNION_LENGTH / 2.0) { name = name + "_right" }
    root.attach(right)
    let right_bend = bend(right, "right_bend", "right")
    let north = run_frame(right, right_bend.built, "north_run")
    let north_length = NORTH_RUN * LEFT_PIECES * PIECE
    let stations = len(NORTH_STATIONS)
    let gap = (north_length - stations * station_length) / stations
    let piece = gap / GAP_PIECES
    z = 0.0
    for k in range(stations) {
        for i in range(GAP_PIECES) {
            let side = 1.0
            if (k * GAP_PIECES + i) % 2 == 1 { side = -1.0 }
            tunnel(north, "north_tunnel_" + k + "_" + i, piece, z, side, false)
            z = z + piece
        }
        station(north, NORTH_STATIONS[k][1], NORTH_STATIONS[k][0], station_length, z)
        z = z + station_length
    }
    tunnel(north, "north_end", END_STUB, z, 1.0, true)

    let train = line_1_train(name, root)
    return { root = root graph = graph union_room = union train = train }
}

// The train's track: the +X-side track through Union (x = track_x), round
// the right bend on its inner track and up the north run. d is the distance
// from the middle of Union's platform outwards; returns [x, z, yaw] in
// Union's frame.
fn line_point(d: f32) -> vec3 {
    let x = SUBWAY_SECTION.track_x
    let half = UNION_LENGTH / 2.0
    let r = BEND_RADIUS - x
    let arc = r * Math.pi / 2.0
    if d < half { return [x, d, 0.0] }
    if d < half + arc {
        let b = Math.pi + (d - half) / r
        return [BEND_RADIUS + r * Math.cos(b), half - r * Math.sin(b), Math.atan2(-Math.sin(b), -Math.cos(b))]
    }
    return [BEND_RADIUS + (d - half - arc), half + r, Math.pi / 2.0]
}

fn line_1_train(name: str, parent: any) -> any {
    let x = SUBWAY_SECTION.track_x
    let r = BEND_RADIUS - x
    let wait_at = UNION_LENGTH / 2.0 + r * Math.pi / 2.0 + TRAIN_WAIT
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
    fn destination(text: str) {
        for sign in signs { sign.set_destination(text) }
    }
    // d: the train's middle along line_point; it waits up the line, comes
    // in, dwells, goes back out.
    let state = { d = wait_at speed = 0.0 phase = "waiting" timer = TRAIN_DELAY target = 0.0 chimed = false }
    // Which sides' doors open at a stop, and how open they are now (0 to 1,
    // moving `doors.direction` per DOOR_TIME).
    let doors = { left = false right = true open = 0.0 direction = 0.0 }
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
            let at = line_point(state.d + (i - (TRAIN_CARS - 1) / 2.0) * spacing)
            cars[i].update_transform([at[0], SUBWAY_SECTION.rail_y, at[1]], [0.0, at[2], 0.0], [1.0, 1.0, 1.0])
        }
    }
    place()
    on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        if doors.direction != 0.0 {
            doors.open = Math.clamp(doors.open + doors.direction * dt / DOOR_TIME, 0.0, 1.0)
            if doors.open == 0.0 || doors.open == 1.0 { doors.direction = 0.0 }
            show_doors()
        }
        if state.phase == "waiting" || state.phase == "dwell" {
            state.timer = state.timer - dt
            // At a station: chime, then close the doors, then leave.
            if state.phase == "dwell" {
                if !state.chimed && state.timer <= DOOR_CHIME_LEAD {
                    state.chimed = true
                    for chime in chimes { chime.play() }
                }
                if state.chimed && state.timer <= DOOR_CHIME_LEAD - DOOR_CLOSE_AFTER && doors.open > 0.0 {
                    doors.direction = -1.0
                }
            }
            if state.timer > 0.0 { return }
            if state.phase == "waiting" {
                state.target = 0.0
                destination("1 Vaughan")
            } else {
                state.target = wait_at
                destination("1 Finch")
            }
            state.phase = "moving"
            state.speed = 0.0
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
        }
        place()
    })
    return { root = root cars = cars set_door_sides = set_door_sides doors = doors }
}

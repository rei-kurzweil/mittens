import { twin_bore, bore_track } from "./ttc/twin_bore.mms"
import { davisville_trench } from "./ttc/davisville_trench.mms"
import { f32 } from "types"
import { subway_station_platform, subway_station_section, SUBWAY_SECTION, STATION_PLATFORM_WIDTH } from "./subway_station_platform.mms"
import { subway_station_flare, flare_x, flare_slope, FLARE_LENGTH } from "./subway_station_flare.mms"
import { subway_tunnel_bend } from "./subway_tunnel.mms"
import { subway_line_tunnel } from "./subway_line_tunnel.mms"
import { subway_car } from "./trains/subway_car.mms"
import { train_engine_lights } from "./ttc/train_engine_lights.mms"
import { platform_signal, SIGNAL_HEAD_WIDTH } from "./ttc/platform_signal.mms"
import { engineer_console } from "./ttc/engineer_console.mms"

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
// apart; side-platform stations need none. Stations other than Union are
// STATION_LENGTH long: the real platforms are about 152 m for a 137 m
// six-car train, and this three-car train is about 47 m. Every
// station (with its flares), bend piece and tunnel piece is a Room in one
// RoomGraph (only rooms within LOAD_DISTANCE links of yours are drawn; the
// Room depth graphics setting shifts that). A graph holds at most 64
// rooms; this line has 63.
//
// A three-car train starts on the bend, rolls into Union, then stops at
// every station to Finch and back. The modelled shuttle uses the same
// track both ways. Doors open onto the platforms beside that track.
// The host sends the train state to the peer. Call train.connect(group,
// address) on join, train.disconnect() on leave, and train.tick(dt) each frame.
// Returns { root, graph, union_room, union_east_wall (x of Union's east
// back wall), train }.
type TtcLine1Options = { name: str, socket?: any, host?: bool, ambient?: any }

export let UNION_LENGTH: f32 = 90.0
let UNION_LAYOUT = "divided"
let STATION_LENGTH = 54.0
let BEND_RADIUS = 90.0
let PIECE = 40.0
let LEFT_PIECES = 12
let GAP_LENGTH = 60.0
let BORE_LENGTH = 120.0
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
    let station_length = STATION_LENGTH
    let root = T { name = name }
    let graph = RoomGraph.load_distance(LOAD_DISTANCE).min_load_distance(1) { name = name + "_rooms" }
    root.attach(graph)
    let chain = { previous = null }

    // A room round `contents` (placed in `frame`), its region the box
    // [centre, half size, yaw] in that frame, linked after the last one.
    fn make_room(frame: any, id: str, label: str, contents: any, region: any) -> any {
        let zone = Zone.cube(region[1]) { name = name + "_" + id + "_zone" }
        let spot = T.position(region[0][0], region[0][1], region[0][2]).rotation(0.0, region[2], 0.0) { zone }
        frame.attach(spot)
        let room = Room.region(zone).label(label) { name = name + "_" + id + "_room" }
        frame.attach(room)
        if contents { room.attach(contents) }
        return room
    }
    fn add_room(frame: any, id: str, label: str, contents: any, region: any) -> any {
        let room = make_room(frame, id, label, contents, region)
        if chain.previous { graph.link(chain.previous, room) }
        chain.previous = room
        return room
    }

    // A station from z along the frame's +Z: a flare (if it needs them),
    // the platforms, a flare. The room and track profile share this centre.
    fn station(frame: any, id: str, label: str, layout: str, length: f32, z: f32) -> any {
        let built = subway_station_platform({
            name = name + "_" + id + "_station" label = label length = length wall_tiles = "brick" layout = layout
        })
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
        let half_width = Math.max(-section.left, built.east_extent) + s.wall + 1.0
        let room_y = (built.room_top - 2.0) / 2.0
        let half_height = (built.room_top + 2.0) / 2.0
        let room = add_room(frame, id, label, unit, [[0.0, room_y, z + total / 2.0], [half_width, half_height, total / 2.0], 0.0])
        // We run on the +X track. Look at the lanes immediately beside it.
        let track_lane = 0
        for i in range(len(section.lanes)) {
            if section.lanes[i].kind == "track" { track_lane = i }
        }
        let left = track_lane > 0 && section.lanes[track_lane - 1].kind == "platform"
        let right = track_lane + 1 < len(section.lanes) && section.lanes[track_lane + 1].kind == "platform"
        return { room = room length = total flare = flare track_x = section.track_x east_wall = section.right
            d = z + total / 2.0 left = left right = right label = label }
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

    // Union's platform halls are three links apart via either entry pair.
    // The default depth of two shows both only in the entry rooms.
    let built = subway_station_platform({
        name = name + "_union_station" label = "Union" length = UNION_LENGTH
        wall_tiles = "square" layout = UNION_LAYOUT union_east_alcove = true
    })
    root.attach(built.root)
    let split = built.divider_x
    let west_edge = built.section.left - s.wall
    let east_edge = built.east_extent + s.wall
    let half = UNION_LENGTH / 2.0
    let room_y = (built.room_top - 2.0) / 2.0
    let room_half_y = (built.room_top + 2.0) / 2.0
    // A signal on the east wall just inside the -Z flare, beside the
    // platform's end, facing the train in the station. Trains turn back
    // at Union and never pass it, so it shows red (and stands inside their
    // envelope, as nothing runs there).
    let union_opening = Math.max(-union_section.opening[0], union_section.opening[1])
    let signal = platform_signal({ name = name + "_union_signal" lit = 0 mount = "wall" post = 0.3 })
    let signal_spot = T.position(union_opening - SIGNAL_HEAD_WIDTH / 2.0 - 0.01, 0.0, -UNION_LENGTH / 2.0 - 1.0) { signal.root }
    built.east.attach(signal_spot)
    let west_room = make_room(root, "union_west", "Union west", built.west,
        [[(west_edge + split) / 2.0, room_y, 0.0], [(split - west_edge) / 2.0, room_half_y, half], 0.0])
    let east_room = make_room(root, "union", "Union east", built.east,
        [[(split + east_edge) / 2.0, room_y, 0.0], [(east_edge - split) / 2.0, room_half_y, half], 0.0])
    let approaches = []
    let entrance = 16.0
    let opening = Math.max(-union_section.opening[0], union_section.opening[1])
    for end in [-1.0, 1.0] {
        let tag = "union_entrance_" + end
        let inner_z = end * (half + entrance / 2.0)
        let outer_z = end * (half + (entrance + union_flare) / 2.0)
        let gate_w = opening + s.wall + 1.0
        let gate_west = make_room(root, tag + "_west", "Union entrance", null,
            [[-gate_w / 2.0, 1.5, inner_z], [gate_w / 2.0, 3.5, entrance / 2.0], 0.0])
        let gate_east = make_room(root, tag + "_east", "Union entrance", null,
            [[gate_w / 2.0, 1.5, inner_z], [gate_w / 2.0, 3.5, entrance / 2.0], 0.0])
        let approach = make_room(root, tag + "_approach", "Union approach", null,
            [[0.0, 1.5, outer_z], [gate_w, 3.5, (union_flare - entrance) / 2.0], 0.0])
        let flare = subway_station_flare({
            name = name + "_union_flare_" + end length = union_flare
            opening_half = opening track_x = union_section.track_x
        })
        let yaw = 0.0
        if end > 0.0 { yaw = Math.pi }
        let shell = T.position(0.0, 0.0, end * union_half).rotation(0.0, yaw, 0.0) { flare.root }
        root.attach(shell)
        graph.link(west_room, gate_west)
        graph.link(gate_west, gate_east, shell)
        graph.link(gate_east, east_room)
        graph.link(gate_east, approach)
        approaches.push(approach)
    }
    graph.link(approaches[0], left_bend.rooms[0])
    chain.previous = approaches[1]
    let union = { label = "Union" d = 0.0 room = east_room east_wall = built.section.right length = 2.0 * union_half
        flare = union_flare track_x = union_section.track_x left = false right = true }

    // Right: from Union's +Z end, turning toward +X, then north.
    let right = T.position(0.0, 0.0, union_half) { name = name + "_right" }
    root.attach(right)
    let right_bend = bend(right, "right_bend", "right")
    let north = run_frame(right, right_bend.built, "north_run")
    let bend_track_radius = BEND_RADIUS - s.track_x
    let bend_end = union_half + bend_track_radius * Math.pi / 2.0
    let stops = [union]
    let flares = []
    let bores = []
    z = 0.0
    for k in range(len(NORTH_STATIONS)) {
        let side = 1.0
        if k % 2 == 1 { side = -1.0 }
        let one = NORTH_STATIONS[k]
        let id = one[1]
        let gap = "north_tunnel_" + k
        let gap_length = GAP_LENGTH
        if id == "eglinton" {
            let outside = davisville_trench(name + "_davisville_trench", GAP_LENGTH)
            let placed = T.position(0.0, 0.0, z) { outside.root }
            let r = outside.region
            let outdoor_room = add_room(north, gap, "Davisville trench", placed,
                [[r[0][0], r[0][1], r[0][2] + z], r[1], 0.0])
            outside.sky.set_rendered(false)
            let ambient = options["ambient"]
            on(graph, "RoomChanged", fn(event) {
                let outdoors = event.to == outdoor_room
                outside.sky.set_rendered(outdoors)
                if ambient {
                    if outdoors { ambient.set_rgb(0.20, 0.29, 0.46) }
                    else { ambient.set_rgb(0.22, 0.21, 0.20) }
                }
            })
        } else if id == "lawrence" || id == "york_mills" || id == "sheppard_yonge" {
            gap_length = BORE_LENGTH
            let bore = twin_bore({ name = name + "_" + gap length = gap_length })
            let placed = T.position(0.0, 0.0, z) { bore.root }
            let r = bore.region
            add_room(north, gap, "Twin bores", placed, [[r[0][0], r[0][1], r[0][2] + z], r[1], 0.0])
            bores.push(z + bend_end)
        } else {
            tunnel(north, gap, GAP_LENGTH, z, side, false)
        }
        z = z + gap_length
        let stop = station(north, one[1], one[0], one[2], station_length, z)
        z = z + stop.length
        stop.d = stop.d + bend_end
        stops.push(stop)
        if stop.flare > 0.0 { flares.push(stop) }
    }
    tunnel(north, "north_end", END_STUB, z, 1.0, true)

    // The train runs Union's east track (its outer track on +X).
    let host = options.host != false
    let train = line_1_train(name, root, stops, flares, bores, bend_end, options.socket, host)

    // The line as a Path (docs/task/path-and-path-constraint.md): the
    // train's track centre from line_point every metre, from Union's west
    // platform end to the north stub's end, at rail height in the route's
    // frame. The editor's "show paths" draws it, to check it against the
    // track before the track is built from it.
    let line_end = bend_end + z + END_STUB
    let path_points = []
    let d = -UNION_LENGTH / 2.0
    while d < line_end {
        let at = line_point(d, union, flares, bores, bend_end)
        path_points.push([at[0], s.rail_y, at[1]])
        d = d + 1.0
    }
    let last = line_point(line_end, union, flares, bores, bend_end)
    path_points.push([last[0], s.rail_y, last[1]])
    let line_path = Path.spacing(0.5) { points(path_points) }
    let path_frame = T { name = name + "_path" line_path }
    root.attach(path_frame)
    return { root = root graph = graph union_room = union.room union_east_wall = union.east_wall train = train path = line_path }
}

// Track centre and heading [x, z, yaw] in Union's frame. d follows
// Union's local Z, the inside of the bend, and then the north frame's Z.
fn line_point(d: f32, union: any, flares: any, bores: any, bend_end: f32) -> vec3 {
    let x = SUBWAY_SECTION.track_x
    let half = UNION_LENGTH / 2.0
    let start = half + union.flare
    let r = BEND_RADIUS - x
    if d < half { return [union.track_x, d, 0.0] }
    if d < start {
        let along = d - half
        return [flare_x(union.track_x, x, along, union.flare), d, Math.atan2(flare_slope(union.track_x, x, along, union.flare), 1.0)]
    }
    if d < bend_end {
        let b = Math.pi + (d - start) / r
        return [BEND_RADIUS + r * Math.cos(b), start - r * Math.sin(b), Math.atan2(-Math.sin(b), -Math.cos(b))]
    }
    let offset = x
    let slope = 0.0
    for stop in flares {
        let half_length = stop.length / 2.0
        let from_center = d - stop.d
        if from_center < -half_length { break }
        if from_center > half_length { continue }
        let along = half_length - Math.abs(from_center)
        offset = stop.track_x
        if along < stop.flare {
            offset = flare_x(x, stop.track_x, along, stop.flare)
            slope = flare_slope(x, stop.track_x, along, stop.flare)
            if from_center > 0.0 { slope = -slope }
        }
        break
    }
    for bore in bores {
        if d < bore { break }
        if d < bore + BORE_LENGTH {
            let track = bore_track(d - bore, BORE_LENGTH)
            offset = track[0]
            slope = track[1]
            break
        }
    }
    return [BEND_RADIUS + (d - bend_end), start + BEND_RADIUS - offset, Math.pi / 2.0 + Math.atan2(slope, 1.0)]
}

fn line_1_train(name: str, parent: any, stops: any, flares: any, bores: any, bend_end: f32, socket: any, host: bool) -> any {
    let union = stops[0]
    let wait_at = (union.length / 2.0 + bend_end) / 2.0
    let cars = []
    let car_parts = []
    let spacing = 0.0
    let root = T { name = name + "_train" }
    parent.attach(root)
    let signs = []
    let chimes = []
    for i in range(TRAIN_CARS) {
        // Open gangways between the cars; the train's two ends stay closed.
        let car = subway_car({ name = name + "_train_car_" + i doors = true rocket_lights = true
            gangway_minus = i > 0 gangway_plus = i < TRAIN_CARS - 1 })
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
            let sign = train_engine_lights({ name = name + "_train_sign_" + i destination = "1 Union" })
            let yaw = 0.0
            if outer < 0.0 { yaw = Math.pi }
            let spot = T.position(0.0, SIGN_Y, outer * (car.length / 2.0 + 0.005)).rotation(0.0, yaw, 0.0) { sign.root }
            car.root.attach(spot)
            signs.push(sign)
        }
    }
    fn destination(direction: f32) {
        let text = "1 Finch"
        if direction < 0.0 { text = "1 Union" }
        for sign in signs { sign.set_destination(text) }
    }
    // `stop` is the station being approached or served. The sign and next
    // stop follow `direction`, independent of the cars' fixed orientation.
    let state = { d = wait_at speed = 0.0 phase = "waiting" timer = TRAIN_DELAY stop = 0 direction = -1.0 chimed = false
        paused = false manual = false throttle = 0.0 }
    let doors = { left = union.left right = union.right open = 0.0 direction = 0.0 }
    let shown = { left = 0.0 right = 0.0 }
    // Two players: the host runs the train and sends its state (every
    // 0.1 s, and at once when it changes phase or its doors move); the peer
    // follows, carrying on between samples.
    let net = { host = host out = null following = false elapsed = 0.0 urgent = false }
    let kind = { d: f32, speed: f32, phase: f32, timer: f32, stop: f32, travel: f32, open: f32, direction: f32, left: f32, right: f32, chimed: f32 }
    fn show_doors() {
        let left = 0.0
        let right = 0.0
        if doors.left { left = doors.open }
        if doors.right { right = doors.open }
        if left != shown.left {
            for car in car_parts { car.set_doors(-1.0, left) }
            shown.left = left
        }
        if right != shown.right {
            for car in car_parts { car.set_doors(1.0, right) }
            shown.right = right
        }
    }
    fn set_door_sides(left: bool, right: bool) {
        doors.left = left
        doors.right = right
        show_doors()
    }
    fn place() {
        for i in range(TRAIN_CARS) {
            let at = line_point(state.d + (i - (TRAIN_CARS - 1) / 2.0) * spacing, union, flares, bores, bend_end)
            cars[i].update_transform([at[0], SUBWAY_SECTION.rail_y, at[1]], [0.0, at[2], 0.0], [1.0, 1.0, 1.0])
        }
    }
    fn chime() {
        state.chimed = true
        for clip in chimes { clip.play() }
    }
    // Next on the console: leave the station now (the chime and doors run
    // as usual), or end the first wait.
    fn skip_dwell() {
        if state.phase == "dwell" && state.timer > DOOR_CHIME_LEAD { state.timer = DOOR_CHIME_LEAD + 0.05 }
        if state.phase == "waiting" { state.timer = 0.0 }
        net.urgent = true
    }
    // Override: manual driving from the console's throttle, ignoring the
    // stations; turning it off resumes the run at the next station ahead.
    fn set_manual(manual: bool) {
        state.manual = manual
        net.urgent = true
        if manual {
            state.phase = "moving"
            if doors.open > 0.0 { doors.direction = -1.0 }
            return
        }
        // Back to the run: the next station ahead in the direction of travel.
        let next = state.stop
        for i in range(len(stops)) {
            let k = i
            if state.direction < 0.0 { k = len(stops) - 1 - i }
            let ahead = (stops[k].d - state.d) * state.direction
            if ahead >= 0.0 {
                next = k
                break
            }
        }
        state.stop = next
        state.phase = "moving"
    }
    // The engineer's console in the front car (the last car's +Z end, which
    // leads toward Finch; on the driver's right by the front window). Stop
    // pauses the train (it brakes to a stop and holds, timers waiting) and
    // shows play to resume; next leaves the station now. Only the host
    // drives; a peer's console shows the diagnostics.
    let front = car_parts[TRAIN_CARS - 1]
    let console = engineer_console({
        name = name + "_engineer_console"
        on_stop = fn(paused) {
            if net.host {
                state.paused = paused
                net.urgent = true
            }
        }
        on_next = fn() { if net.host { skip_dwell() } }
        on_override = fn(manual) { if net.host { set_manual(manual) } }
        on_throttle = fn(value) { state.throttle = value }
    })
    let console_spot = T.position(-(front.width / 2.0 - 0.4), front.floor_top, front.length / 2.0 - 0.5) {
        name = name + "_engineer_console_spot"
        console.root
    }
    front.root.attach(console_spot)
    let diagnostics = { elapsed = 0.0 }
    fn show_diagnostics() {
        let stop = stops[state.stop]
        let label = "?"
        if stop["label"] != null { label = stop.label }
        let paused = ""
        if state.paused { paused = " | PAUSED" }
        if state.manual { paused = paused + " | MANUAL throttle " + Math.round(state.throttle * 100.0) + "%" }
        console.set_text(state.phase + " | " + Math.round(state.speed * 3.6) + " km/h | next " + label + " in "
            + Math.round(Math.abs(stop.d - state.d)) + " m | timer " + Math.round(state.timer) + " s" + paused)
    }
    place()
    on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        if doors.direction != 0.0 {
            doors.open = Math.clamp(doors.open + doors.direction * dt / DOOR_TIME, 0.0, 1.0)
            if doors.open == 0.0 || doors.open == 1.0 { doors.direction = 0.0 }
            show_doors()
        }
        diagnostics.elapsed = diagnostics.elapsed + dt
        if diagnostics.elapsed >= 0.25 {
            diagnostics.elapsed = 0.0
            show_diagnostics()
        }
        let target = stops[state.stop].d
        // Following the host: carry on toward its target between samples.
        if net.following {
            if state.phase == "moving" {
                let ahead = Math.abs(target - state.d)
                let stepped = Math.min(state.speed * dt, ahead)
                if target < state.d { state.d = state.d - stepped } else { state.d = state.d + stepped }
                place()
            }
            return
        }
        if state.paused {
            // Paused: brake to a stop where it is and hold; timers wait.
            if state.phase == "moving" && state.speed > 0.0 {
                state.speed = Math.max(state.speed - TRAIN_BRAKE * dt, 0.0)
                let ahead = Math.abs(target - state.d)
                let coast = Math.min(state.speed * dt, ahead)
                if target < state.d { state.d = state.d - coast } else { state.d = state.d + coast }
                place()
            }
            return
        }
        if state.manual {
            // Override: the throttle sets the speed wanted (up to
            // TRAIN_SPEED), reached at the usual acceleration and braking;
            // held at a stop until the doors are shut; stopped at the ends.
            let wanted = state.throttle * TRAIN_SPEED
            if doors.open > 0.0 { wanted = 0.0 }
            if state.speed < wanted {
                state.speed = Math.min(state.speed + TRAIN_ACCEL * dt, wanted)
            } else {
                state.speed = Math.max(state.speed - TRAIN_BRAKE * dt, wanted)
            }
            let low = stops[0].d
            let high = stops[len(stops) - 1].d
            state.d = Math.clamp(state.d + state.direction * state.speed * dt, low, high)
            if state.d == low || state.d == high { state.speed = 0.0 }
            place()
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
            if state.phase == "dwell" {
                doors.open = 0.0
                doors.direction = 0.0
                show_doors()
                if state.stop == 0 || state.stop == len(stops) - 1 {
                    state.direction = -state.direction
                    destination(state.direction)
                }
                state.stop = state.stop + state.direction
            }
            state.phase = "moving"
            state.speed = 0.0
            net.urgent = true
            return
        }
        let remaining = Math.abs(target - state.d)
        // Speed up to TRAIN_SPEED, braking in time to stop on the target.
        let braking = Math.sqrt(2.0 * TRAIN_BRAKE * remaining)
        state.speed = Math.min(Math.min(state.speed + TRAIN_ACCEL * dt, TRAIN_SPEED), braking)
        let step = Math.min(state.speed * dt, remaining)
        if target < state.d { state.d = state.d - step } else { state.d = state.d + step }
        if remaining - step <= 0.01 {
            state.d = target
            state.speed = 0.0
            state.phase = "dwell"
            state.timer = TRAIN_DWELL
            state.chimed = false
            doors.direction = 1.0
            let stop = stops[state.stop]
            set_door_sides(stop.left, stop.right)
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
        let left = 0.0
        let right = 0.0
        if doors.left { left = 1.0 }
        if doors.right { right = 1.0 }
        net.out.write({ d = state.d speed = state.speed phase = phase timer = state.timer stop = state.stop travel = state.direction
            open = doors.open direction = doors.direction left = left right = right chimed = chimed })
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
            if value.travel != state.direction { destination(value.travel) }
            state.d = value.d
            state.speed = value.speed
            state.timer = value.timer
            state.stop = value.stop
            state.direction = value.travel
            state.phase = "waiting"
            if value.phase > 0.5 { state.phase = "moving" }
            if value.phase > 1.5 { state.phase = "dwell" }
            // The host's chime, here too.
            let chimed = value.chimed > 0.5
            if chimed && !state.chimed { chime() }
            state.chimed = chimed
            doors.open = value.open
            doors.direction = value.direction
            set_door_sides(value.left > 0.5, value.right > 0.5)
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

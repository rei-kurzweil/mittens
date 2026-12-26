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
import { washroom_hall } from "./ttc/washroom_hall.mms"
import { union_concourse } from "./ttc/union_concourse.mms"
import { security_hallway, line_security_layout } from "./ttc/security_hallway.mms"
import { security_stairs } from "./ttc/security_stairs.mms"
import { security_depths } from "./ttc/security_depths.mms"
import { line_2_crossing, LINE_2_DOORWAY_WIDTH } from "./ttc/line_2_crossing.mms"

// TTC Line 1 blocked out underground (examples/ttc_line_1.mms). Union is a
// full-length station at the origin, its tracks along local Z. From each
// end the line swings round a big quarter circle to run the same way
// (local +X, "north"), the U Line 1 makes under downtown:
//   - left (the -Z end): LEFT_PIECES straight tunnel pieces, then a
//     station (St Andrew, for now), then a short stub to a wall;
//   - right (the +Z end): the Yonge side, King to Finch in order, one
//     straight piece (tunnel, twin bores or the Davisville trench) before
//     each station, as long as the stations' spacing leaves (estimated,
//     about 15 km in all), then a stub to a wall.
// Each station has its real kind of platforms (STATION_LAYOUTS: side,
// island, spanish at Sheppard-Yonge, centre_track at Davisville, divided
// at Union and North York Centre). A station wider than the tunnel has a
// flare at each end (subway_station_flare.mms) where its tracks spread
// apart; side-platform stations need none. Stations other than Union are
// STATION_LENGTH long: the real platforms are about 152 m for a 137 m
// six-car train, and this three-car train is about 47 m. Every
// station (with its flares), bend piece and tunnel piece is a Room in one
// RoomGraph (only rooms within LOAD_DISTANCE links of yours are drawn; the
// Room depth graphics setting shifts that). A graph holds at most 128
// rooms; this line has 69.
//
// The line is data: the pieces each side of Union (`west`, `north`) give
// the corridor's centreline as a Path (`line`: the west run, its bend,
// Union, the east bend, the north run), and every piece and room is placed
// at a frame sampled from it, stations by their position along it. The
// train's track is a second Path (`track`), the centreline moved sideways
// by the track's offset (Union's and each flared station's track, their S
// curves, the twin bores'); the train is placed along it. Editing the line
// moves everything with it (docs/task/path-and-path-constraint.md).
//
// A three-car train starts on the bend, rolls into Union, then stops at
// every station to Finch and back. The modelled shuttle uses the same
// track both ways. Doors open onto the platforms beside that track.
// The host sends the train state to the peer. Call train.connect(group,
// address) on join, train.disconnect() on leave, and train.tick(dt) each frame.
// Returns { root, graph, union_room, union_east_wall (x of Union's east
// back wall), train, path (the line's centreline Path), track (the train's
// track Path), stops ([{ id, label, room, platform_wall, platform_ceiling,
// platform_half, ... }], Union to Finch), security (Bloor-Yonge's
// security_hallway: its room, door and buttons, hallway_room, depths (security_depths), and
// add_room(id, label, contents, region) in its frame), connect(group,
// address) and disconnect() (the washrooms' doors and taps; the train's are
// its own) }.
//
// Off the platforms: Union has a concourse over its platforms
// (ttc/union_concourse.mms); Bloor-Yonge has stairs down to a bit of Line 2
// crossing under it (ttc/line_2_crossing.mms) and a washroom hall
// (ttc/washroom_hall.mms). From Line 2's platform more stairs
// (ttc/security_stairs.mms) go down to the security corridor
// (ttc/security_hallway.mms), the boiler room and the missile silo
// (ttc/security_depths.mms). ttc/line_security.mms builds the security
// room there and the stations' turrets (attach it, or the corridor ends at
// an empty floor).
type TtcLine1Options = { name: str, socket?: any, host?: bool, ambient?: any }

export let UNION_LENGTH: f32 = 90.0
let UNION_LAYOUT = "divided"
let STATION_LENGTH = 54.0
let BEND_RADIUS = 90.0
// Few long pieces: a room each.
let PIECE = 120.0
let LEFT_PIECES = 4
let END_STUB = 20.0
let LOAD_DISTANCE = 2
// Bloor-Yonge: the washroom hall, and the stairs down to Line 2.
let CROSSING_STATION = "bloor_yonge"
// The silo's mouth from below.
let NIGHT_GLOW = [0.30, 0.38, 0.75]
let WASHROOM_DOORWAY = { z = -10.0 width = 3.0 height = 2.4 }
let LINE_2_DOORWAY = { z = 8.0 width = LINE_2_DOORWAY_WIDTH height = 2.4 }
// [label, id (in component names), layout, spacing], south to north.
// spacing: metres from the previous station's centre to this one's along
// the line (King's from Union's), so the tunnel between them is that less
// both stations' halves (and, for King, the east bend). ESTIMATES (about
// 15.3 km in all, against about 16 km Union to Finch); replace with
// distances from the TTC's GTFS stops (docs/task/path-and-path-constraint.md).
let NORTH_STATIONS = [
    ["King", "king", "side", 550.0], ["Queen", "queen", "side", 400.0], ["TMU", "tmu", "side", 400.0],
    ["College", "college", "side", 450.0], ["Wellesley", "wellesley", "side", 600.0],
    ["Bloor-Yonge", "bloor_yonge", "side", 550.0], ["Rosedale", "rosedale", "side", 750.0],
    ["Summerhill", "summerhill", "side", 800.0], ["St Clair", "st_clair", "side", 650.0],
    ["Davisville", "davisville", "centre_track", 1800.0], ["Eglinton", "eglinton", "island", 800.0],
    ["Lawrence", "lawrence", "island", 2000.0], ["York Mills", "york_mills", "island", 1800.0],
    ["Sheppard-Yonge", "sheppard_yonge", "spanish", 1600.0], ["North York Centre", "north_york_centre", "divided", 800.0],
    ["Finch", "finch", "island", 1300.0]
]
// The shortest tunnel between two stations, whatever the spacing says.
let MIN_GAP = 40.0
let TRAIN_CARS = 3
let CAR_GAP = 0.6
// The engineer console's diagnostics line, rewritten every 0.25 s: paused
// (each rewrite rebuilds the text and lays out its wrapping box, which
// seemed to slow frames).
let CONSOLE_DIAGNOSTICS = false
let TRAIN_DELAY = 10.0
// The Toronto Rocket in service: 75 km/h, 0.9 m/s^2 up, 1.35 m/s^2 braking
// (docs/task/path-and-path-constraint.md, "Real speeds").
let TRAIN_DWELL = 30.0
let TRAIN_SPEED = 20.8
let TRAIN_ACCEL = 0.9
let TRAIN_BRAKE = 1.35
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

    // What draws only while you're in one of `rooms`, though it's within
    // the graph's two links from further off: big or lit places out of
    // sight until then (a loaded light costs every pixel drawn).
    let near_only = []
    fn draw_near(node: any, rooms: any) {
        node.set_rendered(false)
        near_only.push({ node = node rooms = rooms shown = false })
    }
    on(graph, "RoomChanged", fn(event) {
        for entry in near_only {
            let shown = false
            for room in entry.rooms { if event.to == room { shown = true } }
            if shown != entry.shown {
                entry.shown = shown
                entry.node.set_rendered(shown)
            }
        }
    })

    // A room round `contents` (placed in `frame`), its region the box
    // [centre, half size, yaw] in that frame (and, optionally fourth, one
    // more such box), linked after the last one.
    fn make_room(frame: any, id: str, label: str, contents: any, region: any) -> any {
        let zone = Zone.cube(region[1]) { name = name + "_" + id + "_zone" }
        let spot = T.position(region[0][0], region[0][1], region[0][2]).rotation(0.0, region[2], 0.0) { zone }
        frame.attach(spot)
        let zones = [zone]
        if len(region) > 3 {
            let more = region[3]
            let extra = Zone.cube(more[1]) { name = name + "_" + id + "_zone_2" }
            let extra_spot = T.position(more[0][0], more[0][1], more[0][2]).rotation(0.0, more[2], 0.0) { extra }
            frame.attach(extra_spot)
            zones.push(extra)
        }
        let room = Room.region(zones).label(label) { name = name + "_" + id + "_room" }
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

    // Union with its flares, centred on Union's mark: the bends start this
    // far either side.
    let union_section = subway_station_section(UNION_LAYOUT, STATION_PLATFORM_WIDTH)
    let union_flare = flare_length(union_section)
    let union_half = UNION_LENGTH / 2.0 + union_flare
    let arc = BEND_RADIUS * Math.pi / 2.0

    // ---- The line as data (docs/task/path-and-path-constraint.md). ----
    // The pieces each side of Union, in order out from it: the west run
    // (St Andrew, for now) and the north run (King to Finch). Each piece has
    // a kind, an id and its length along the line; stations their label and
    // layout (their length includes their flares).
    fn station_piece(id: str, label: str, layout: str) -> any {
        let section = subway_station_section(layout, STATION_PLATFORM_WIDTH)
        return { kind = "station" id = id label = label layout = layout
            length = STATION_LENGTH + 2.0 * flare_length(section) }
    }
    let west = []
    for i in range(LEFT_PIECES) {
        let side = 1.0
        if i % 2 == 1 { side = -1.0 }
        west.push({ kind = "tunnel" id = "left_tunnel_" + i length = PIECE side = side })
    }
    west.push(station_piece("st_andrew", "St Andrew", "side"))
    west.push({ kind = "stub" id = "left_end" length = END_STUB side = 1.0 })
    let north = []
    // From Union's centre to the start of the north run.
    let behind = union_half + arc
    for k in range(len(NORTH_STATIONS)) {
        let one = NORTH_STATIONS[k]
        let side = 1.0
        if k % 2 == 1 { side = -1.0 }
        let gap = "north_tunnel_" + k
        let stop = station_piece(one[1], one[0], one[2])
        // One piece for the whole gap (one room).
        let gap_length = Math.max(MIN_GAP, one[3] - behind - stop.length / 2.0)
        if one[1] == "eglinton" {
            north.push({ kind = "trench" id = gap length = gap_length })
        } else if one[1] == "lawrence" || one[1] == "york_mills" || one[1] == "sheppard_yonge" {
            north.push({ kind = "bores" id = gap length = gap_length })
        } else {
            north.push({ kind = "tunnel" id = gap length = gap_length side = side })
        }
        north.push(stop)
        behind = stop.length / 2.0
    }
    north.push({ kind = "stub" id = "north_end" length = END_STUB side = 1.0 })
    let west_length = 0.0
    for piece in west { west_length = west_length + piece.length }
    let north_length = 0.0
    for piece in north { north_length = north_length + piece.length }

    // The corridor's centreline, in travel order from the west stub's far
    // end: the west run (heading -X), the west bend, Union (heading +Z), the
    // east bend, the north run (heading +X). Everything is placed at frames
    // sampled from it (`s`, metres along it); editing it moves them all.
    let line_path = Path.spacing(0.5) {
        start([BEND_RADIUS + west_length, s.rail_y, -(union_half + BEND_RADIUS)], -Math.pi / 2.0)
        segments([
            { straight = west_length },
            { arc = BEND_RADIUS angle = Math.pi / 2.0 },
            { straight = 2.0 * union_half },
            { arc = BEND_RADIUS angle = Math.pi / 2.0 },
            { straight = north_length }
        ])
    }
    let line_frame = T { name = name + "_line" line_path }
    root.attach(line_frame)
    let s_union = west_length + arc + union_half
    let s_north = s_union + union_half + arc

    // A transform at `s_along` on the line at platform height, facing along
    // it (turned `turn` more about Y). The line is level, so its frames are
    // a yaw.
    fn at_line(s_along: f32, turn: f32, label: str) -> any {
        let frame = line_path.frame(s_along)
        let p = frame[0]
        let q = frame[1]
        let spot = T.position(p[0], 0.0, p[2]).rotation(0.0, 2.0 * Math.atan2(q[1], q[3]) + turn, 0.0) {
            name = name + "_" + label + "_at"
        }
        root.attach(spot)
        return spot
    }

    // A station centred at `centre` on the line: a flare (if it needs them),
    // the platforms, a flare. Its room follows its frame.
    fn station(centre: f32, turn: f32, id: str, label: str, layout: str, length: f32) -> any {
        let doorways = null
        if id == CROSSING_STATION { doorways = [WASHROOM_DOORWAY, LINE_2_DOORWAY] }
        let built = subway_station_platform({
            name = name + "_" + id + "_station" label = label length = length wall_tiles = "brick" layout = layout
            east_doorways = doorways
        })
        let section = built.section
        let flare = flare_length(section)
        let total = length + 2.0 * flare
        let spot = at_line(centre, turn, id)
        let unit = T { built.root }
        if flare > 0.0 {
            let opening = Math.max(-section.opening[0], section.opening[1])
            for end in [-1.0, 1.0] {
                let piece = subway_station_flare({ name = name + "_" + id + "_flare_" + end length = flare opening_half = opening track_x = section.track_x })
                // Each runs from the tunnel's end in to the platforms: the
                // far one turned round.
                let yaw = 0.0
                if end > 0.0 { yaw = Math.pi }
                let flare_spot = T.position(0.0, 0.0, end * total / 2.0).rotation(0.0, yaw, 0.0) { piece.root }
                unit.attach(flare_spot)
            }
        }
        // Out to the side walls and up to the ceiling over the tracks.
        let half_width = Math.max(-section.left, built.east_extent) + s.wall + 1.0
        let room_y = (built.room_top - 2.0) / 2.0
        let half_height = (built.room_top + 2.0) / 2.0
        let room = add_room(spot, id, label, unit, [[0.0, room_y, 0.0], [half_width, half_height, total / 2.0], 0.0])
        // We run on the +X track. Look at the lanes immediately beside it.
        let track_lane = 0
        for i in range(len(section.lanes)) {
            if section.lanes[i].kind == "track" { track_lane = i }
        }
        let left = track_lane > 0 && section.lanes[track_lane - 1].kind == "platform"
        let right = track_lane + 1 < len(section.lanes) && section.lanes[track_lane + 1].kind == "platform"
        return { room = room length = total flare = flare track_x = section.track_x east_wall = section.right
            s = centre left = left right = right label = label
            id = id frame = spot platform_wall = section.right platform_ceiling = built.platform_ceiling platform_half = length / 2.0 }
    }

    // A piece built along local +Z from its origin, placed at `s_origin` on
    // the line (turned `turn`), its room following.
    fn tunnel(s_origin: f32, turn: f32, id: str, length: f32, side: f32, end_wall: bool) -> any {
        let piece = subway_line_tunnel({ name = name + "_" + id length = length alcove_side = side end_wall = end_wall })
        let spot = at_line(s_origin, turn, id)
        return add_room(spot, id, "Tunnel", piece.root, [piece.region[0], piece.region[1], 0.0])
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

    // West: the bend from Union's -Z end (turned half round, so +Z points
    // out of it), then its pieces out along the line's reverse.
    // Union in the middle of the chain: the left side links into it from
    // the far end inwards, so build the left chain first, then Union.
    let left = at_line(s_union - union_half, Math.pi, "left")
    let left_bend = bend(left, "left_bend", "left")
    let outward = 0.0
    for piece in west {
        // Built outward from the bend: origin at the bend end of the piece.
        let s_origin = west_length - outward
        if piece.kind == "station" {
            station(s_origin - piece.length / 2.0, Math.pi, piece.id, piece.label, piece.layout, STATION_LENGTH)
        } else {
            tunnel(s_origin, Math.pi, piece.id, piece.length, piece.side, piece.kind == "stub")
        }
        outward = outward + piece.length
    }

    // Union, at its mark on the line. Its platform halls are three links
    // apart via either entry pair; the default depth of two shows both only
    // in the entry rooms.
    let union_frame = at_line(s_union, 0.0, "union")
    let built = subway_station_platform({
        name = name + "_union_station" label = "Union" length = UNION_LENGTH
        wall_tiles = "square" layout = UNION_LAYOUT union_east_alcove = true union_concourse = true
    })
    union_frame.attach(built.root)
    let split = built.divider_x
    let west_edge = built.section.left - s.wall
    let east_edge = built.east_extent + s.wall
    let half = UNION_LENGTH / 2.0
    // Each side's region stops under the second floor.
    let room_y = 1.5
    let room_half_y = 3.5
    let alcove = built.alcove
    let recess = [[(alcove.wall + east_edge) / 2.0, (built.room_top - 2.0) / 2.0, (alcove.z0 + alcove.z1) / 2.0],
        [(east_edge - alcove.wall) / 2.0, (built.room_top + 2.0) / 2.0, (alcove.z1 - alcove.z0) / 2.0], 0.0]
    // A signal on the east wall just inside the -Z flare, beside the
    // platform's end, facing the train in the station. Trains turn back
    // at Union and never pass it, so it shows red (and stands inside their
    // envelope, as nothing runs there).
    let union_opening = Math.max(-union_section.opening[0], union_section.opening[1])
    let signal = platform_signal({ name = name + "_union_signal" lit = 0 mount = "wall" post = 0.3 })
    let signal_spot = T.position(union_opening - SIGNAL_HEAD_WIDTH / 2.0 - 0.01, 0.0, -UNION_LENGTH / 2.0 - 1.0) { signal.root }
    built.east.attach(signal_spot)
    let west_room = make_room(union_frame, "union_west", "Union west", built.west,
        [[(west_edge + split) / 2.0, room_y, 0.0], [(split - west_edge) / 2.0, room_half_y, half], 0.0])
    let east_room = make_room(union_frame, "union", "Union east", built.east,
        [[(split + east_edge) / 2.0, room_y, 0.0], [(east_edge - split) / 2.0, room_half_y, half], 0.0])
    // The second floor, its room taking in the recess with the stairs: it's
    // out of sight from the platform.
    let upstairs = union_concourse({ name = name + "_union_concourse" alcove = alcove })
    let concourse_room = make_room(union_frame, "union_concourse", "Union concourse", upstairs.root,
        [upstairs.region[0], upstairs.region[1], upstairs.region[2], recess])
    draw_near(upstairs.root, [concourse_room])
    graph.link(east_room, concourse_room)
    let approaches = []
    let entrance = 16.0
    let opening = Math.max(-union_section.opening[0], union_section.opening[1])
    for end in [-1.0, 1.0] {
        let tag = "union_entrance_" + end
        let inner_z = end * (half + entrance / 2.0)
        let outer_z = end * (half + (entrance + union_flare) / 2.0)
        let gate_w = opening + s.wall + 1.0
        let gate_west = make_room(union_frame, tag + "_west", "Union entrance", null,
            [[-gate_w / 2.0, 1.5, inner_z], [gate_w / 2.0, 3.5, entrance / 2.0], 0.0])
        let gate_east = make_room(union_frame, tag + "_east", "Union entrance", null,
            [[gate_w / 2.0, 1.5, inner_z], [gate_w / 2.0, 3.5, entrance / 2.0], 0.0])
        let approach = make_room(union_frame, tag + "_approach", "Union approach", null,
            [[0.0, 1.5, outer_z], [gate_w, 3.5, (union_flare - entrance) / 2.0], 0.0])
        let flare = subway_station_flare({
            name = name + "_union_flare_" + end length = union_flare
            opening_half = opening track_x = union_section.track_x
        })
        let yaw = 0.0
        if end > 0.0 { yaw = Math.pi }
        let shell = T.position(0.0, 0.0, end * union_half).rotation(0.0, yaw, 0.0) { flare.root }
        union_frame.attach(shell)
        graph.link(west_room, gate_west)
        graph.link(gate_west, gate_east, shell)
        graph.link(gate_east, east_room)
        graph.link(gate_east, approach)
        approaches.push(approach)
    }
    graph.link(approaches[0], left_bend.rooms[0])
    chain.previous = approaches[1]
    let union = { label = "Union" s = s_union room = east_room east_wall = built.section.right length = 2.0 * union_half
        flare = union_flare track_x = union_section.track_x left = false right = true id = "union" frame = union_frame }

    // North: the bend from Union's +Z end, then its pieces along the line.
    let right = at_line(s_union + union_half, 0.0, "right")
    bend(right, "right_bend", "right")
    let stops = [union]
    let flared = []
    let bores = []
    let washrooms = []
    let to_security = { hallway = null }
    let along = s_north
    for piece in north {
        if piece.kind == "station" {
            let stop = station(along + piece.length / 2.0, 0.0, piece.id, piece.label, piece.layout, STATION_LENGTH)
            stops.push(stop)
            if stop.flare > 0.0 { flared.push(stop) }
            if stop.id == CROSSING_STATION {
                let crossing = line_2_crossing({ name = name + "_" + stop.id + "_line_2" wall = stop.platform_wall wall_thick = s.wall
                    doorway = LINE_2_DOORWAY })
                let stairwell = make_room(stop.frame, stop.id + "_stairwell", "Stairs to Line 2", crossing.stairwell.root, crossing.stairwell.region)
                let lower = make_room(stop.frame, stop.id + "_line_2", "Yonge (Line 2)", crossing.station.root, crossing.station.region)
                graph.link(stop.room, stairwell)
                graph.link(stairwell, lower)
                let hall = washroom_hall({ name = name + "_" + stop.id + "_washrooms" wall = stop.platform_wall wall_thick = s.wall
                    doorway = WASHROOM_DOORWAY })
                let hall_room = make_room(stop.frame, stop.id + "_hall", "Washrooms", hall.hall.root, hall.hall.region)
                graph.link(stop.room, hall_room)
                let inside = [hall_room]
                for one in [["women", "Women", hall.women], ["non_binary", "Non-binary", hall.non_binary]] {
                    let room = make_room(stop.frame, stop.id + "_" + one[0], one[1], one[2].root, one[2].region)
                    graph.link(hall_room, room)
                    washrooms.push({ room = room washroom = one[2].washroom })
                    inside.push(room)
                }
                // The washrooms show only from their hall.
                for one in [hall.women, hall.non_binary] { draw_near(one.root, inside) }
                // Down from Line 2's far end, across from its stairs: the
                // security corridor, the boiler room and the silo, laid out
                // as the Subway Station's (no vents), placed so the
                // corridor's east end is the stairs' lobby's opening. The
                // corridor runs on along the station's +Z.
                let down = security_stairs({ name = name + "_security_stairs" x = crossing.end.x z = crossing.end.z level = crossing.end.level })
                let down_room = make_room(stop.frame, stop.id + "_security_stairs", "Stairs to security", down.root, down.region)
                graph.link(lower, down_room)
                draw_near(crossing.station.root, [stairwell, lower, down_room])
                let layout = line_security_layout()
                let corridor = security_hallway({ name = name + "_security_hallway" layout = layout })
                let from = corridor.entrance
                let security_frame = T.position(down.exit[0] - from[2], down.exit[1] - from[1], down.exit[2] + from[0]).rotation(0.0, Math.pi / 2.0, 0.0) {
                    name = name + "_security_at"
                }
                stop.frame.attach(security_frame)
                let corridor_room = make_room(security_frame, stop.id + "_security_hallway", "Security corridor", corridor.root, corridor.region)
                corridor_room.attach(corridor.door_root)
                graph.link(down_room, corridor_room)
                let depths = security_depths({ name = name + "_security_depths" layout = layout graph = graph corridor = corridor_room
                    sky = NIGHT_GLOW })
                security_frame.attach(depths.root)
                // Where the layout's frame is in the station's, and the way
                // down on foot from Line 1's platform to the security room
                // (both in the station's coordinates).
                let origin = [down.exit[0] - from[2], down.exit[1] - from[1], down.exit[2] + from[0]]
                corridor.origin = origin
                corridor.layout = layout
                corridor.stop = stop
                let way = []
                for point in crossing.walk { way.push(point) }
                for point in down.walk { way.push(point) }
                way.push([down.exit[0], down.exit[1], down.exit[2] + 0.6])
                for point in corridor.walk { way.push([origin[0] + point[2], origin[1] + point[1], origin[2] - point[0]]) }
                corridor.way = way
                corridor.hallway_room = corridor_room
                // Where line_security hangs a turret on the way down.
                corridor.stairwell = { room = stairwell turret = crossing.stairwell.turret }
                corridor.depths = depths
                corridor.add_room = fn(id, label, contents, region) { return make_room(security_frame, id, label, contents, region) }
                to_security.hallway = corridor
            }
        } else if piece.kind == "trench" {
            let outside = davisville_trench(name + "_davisville_trench", piece.length)
            let spot = at_line(along, 0.0, piece.id)
            let outdoor_room = add_room(spot, piece.id, "Davisville trench", outside.root, [outside.region[0], outside.region[1], 0.0])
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
        } else if piece.kind == "bores" {
            let bore = twin_bore({ name = name + "_" + piece.id length = piece.length })
            let spot = at_line(along, 0.0, piece.id)
            add_room(spot, piece.id, "Twin bores", bore.root, [bore.region[0], bore.region[1], 0.0])
            bores.push({ start = along length = piece.length })
        } else {
            tunnel(along, 0.0, piece.id, piece.length, piece.side, piece.kind == "stub")
        }
        along = along + piece.length
    }

    // A washroom's mirror and taps run only while you're in it.
    on(graph, "RoomChanged", fn(event) {
        for entry in washrooms {
            if event.to == entry.room { entry.washroom.set_active(true) }
            else if event.from == entry.room { entry.washroom.set_active(false) }
        }
    })
    fn connect(group: any, address: any) {
        for entry in washrooms { for part in entry.washroom.synced { part.connect(options.socket, group, address) } }
    }
    fn disconnect() {
        for entry in washrooms { for part in entry.washroom.synced { part.disconnect() } }
    }

    // The train's track: the centreline moved sideways (along the line's
    // local +X) by the track's offset there: Union's track and the S into
    // it, each flared station's track and its S curves, the twin bores' S.
    fn track_offset(s_along: f32) -> f32 {
        let x = s.track_x
        let from_union = Math.abs(s_along - s_union)
        if from_union <= union_half {
            let from_end = union_half - from_union
            if from_end < union_flare { return flare_x(x, union_section.track_x, from_end, union_flare) }
            return union_section.track_x
        }
        for stop in flared {
            let from_end = stop.length / 2.0 - Math.abs(s_along - stop.s)
            if from_end >= 0.0 {
                if from_end < stop.flare { return flare_x(x, stop.track_x, from_end, stop.flare) }
                return stop.track_x
            }
        }
        for bore in bores {
            if s_along >= bore.start && s_along <= bore.start + bore.length {
                return bore_track(s_along - bore.start, bore.length)[0]
            }
        }
        return x
    }
    // Sampled every metre of the line; track_d[i] is the track's length up
    // to line metre i (it differs on the bends, where the track runs inside).
    let line_length = line_path.length()
    let track_points = []
    let track_d = []
    let travelled = 0.0
    let previous = null
    let step = 0.0
    while step <= line_length {
        let frame = line_path.frame(step)
        let p = frame[0]
        let yaw = 2.0 * Math.atan2(frame[1][1], frame[1][3])
        let offset = track_offset(step)
        let point = [p[0] + Math.cos(yaw) * offset, s.rail_y, p[2] - Math.sin(yaw) * offset]
        if previous {
            let dx = point[0] - previous[0]
            let dz = point[2] - previous[2]
            travelled = travelled + Math.sqrt(dx * dx + dz * dz)
        }
        track_points.push(point)
        track_d.push(travelled)
        previous = point
        step = step + 1.0
    }
    let track_path = Path.spacing(0.5) { points(track_points) }
    let track_frame = T { name = name + "_track" track_path }
    root.attach(track_frame)
    // A line position as a distance along the track.
    fn track_at(s_along: f32) -> f32 {
        let i = Math.clamp(Math.round(s_along), 0, len(track_d) - 1)
        return track_d[i]
    }
    for stop in stops { stop.d = track_at(stop.s) }

    // The train runs Union's east track (its outer track on +X), starting
    // halfway round the east bend.
    let host = options.host != false
    let wait_at = track_at(s_union + union_half + arc / 2.0)
    let train = line_1_train(name, root, stops, track_path, wait_at, options.socket, host)
    return { root = root graph = graph union_room = union.room union_east_wall = union.east_wall train = train
        path = line_path track = track_path stops = stops security = to_security.hallway connect = connect disconnect = disconnect }
}

fn line_1_train(name: str, parent: any, stops: any, track_path: any, wait_at: f32, socket: any, host: bool) -> any {
    let union = stops[0]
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
            gangway_minus = i > 0 gangway_plus = i < TRAIN_CARS - 1 front_opens = i == TRAIN_CARS - 1 })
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
        // outbound (the track path's yaw), so the first car's end is turned round.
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
    // Each car rides the track on a PathConstraint, stepped in the physics
    // step before the carry (riders aboard move with the same step): the
    // middle car leads, the others follow at their spacing, so they can't
    // drift apart. The script decides (go_to, run, hold); the rail moves.
    let middle = (TRAIN_CARS - 1) / 2.0
    // Each car sits on the track at its own contacts (its bogie centres,
    // from subway_car).
    let lead = PathConstraint.path(track_path).at(wait_at).max_speed(TRAIN_SPEED).accel(TRAIN_ACCEL)
        .brake(TRAIN_BRAKE).contacts(car_parts[middle].contacts) { name = name + "_train_rail" }
    for i in range(TRAIN_CARS) {
        if i == middle {
            car_parts[i].root.attach(lead)
        } else {
            let follower = PathConstraint.path(track_path).follow(lead, (i - middle) * spacing).contacts(car_parts[i].contacts) {
                name = name + "_train_rail_" + i
            }
            car_parts[i].root.attach(follower)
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
    on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        if doors.direction != 0.0 {
            doors.open = Math.clamp(doors.open + doors.direction * dt / DOOR_TIME, 0.0, 1.0)
            if doors.open == 0.0 || doors.open == 1.0 { doors.direction = 0.0 }
            show_doors()
        }
        diagnostics.elapsed = diagnostics.elapsed + dt
        if CONSOLE_DIAGNOSTICS && diagnostics.elapsed >= 0.25 {
            diagnostics.elapsed = 0.0
            show_diagnostics()
        }
        state.d = lead.s()
        state.speed = lead.speed()
        let target = stops[state.stop].d
        // Following the host: the same commands, corrected by its samples.
        if net.following {
            if state.phase == "moving" { lead.go_to(target) } else { lead.hold() }
            return
        }
        if state.paused {
            // Paused: brake to a stop where it is and hold; timers wait.
            lead.hold()
            return
        }
        if state.manual {
            // Override: the throttle sets the speed wanted (up to
            // TRAIN_SPEED), reached at the rail's acceleration and braking;
            // held at a stop until the doors are shut; stopped at the ends.
            let wanted = state.throttle * TRAIN_SPEED
            if doors.open > 0.0 { wanted = 0.0 }
            let low = stops[0].d
            let high = stops[len(stops) - 1].d
            if (state.direction > 0.0 && state.d >= high) || (state.direction < 0.0 && state.d <= low) { wanted = 0.0 }
            lead.run(state.direction * wanted)
            return
        }
        if state.phase == "waiting" || state.phase == "dwell" {
            lead.hold()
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
            net.urgent = true
            return
        }
        // Moving: the rail speeds up and brakes us onto the station.
        lead.go_to(target)
        if lead.arrived() && Math.abs(state.d - target) < 0.05 {
            state.phase = "dwell"
            state.timer = TRAIN_DWELL
            state.chimed = false
            doors.direction = 1.0
            let stop = stops[state.stop]
            set_door_sides(stop.left, stop.right)
            net.urgent = true
        }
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
            // Corrections only when it's drifted: the rail runs the same
            // commands here between samples.
            if Math.abs(lead.s() - value.d) > 0.5 {
                lead.set_s(value.d)
                lead.set_speed(value.speed)
            }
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
    // For who rides it by script: where it is along the track, the stop it's
    // at or making for, which way it's going, and whether it stands there
    // with its doors open. held: paused or driven by hand.
    fn status() -> any {
        return { d = state.d stop = state.stop direction = state.direction phase = state.phase
            open = state.phase == "dwell" && doors.open > 0.9 && doors.direction >= 0.0 held = state.paused || state.manual }
    }
    return { root = root cars = cars parts = car_parts status = status front = front set_door_sides = set_door_sides doors = doors
        connect = connect disconnect = disconnect tick = tick }
}

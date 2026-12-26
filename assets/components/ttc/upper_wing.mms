import { f32, str, vec3 } from "types"
import { subway_dark_surface } from "../towns/subway_loop_terrain.mms"
import { subway_upper_station, subway_upper_underside } from "../towns/subway_upper_station.mms"
import { subway_tiled_wing } from "../towns/subway_tiled_wing.mms"
import { upper_stairs } from "./upper_stairs.mms"
import { security_hallway, line_security_layout } from "./security_hallway.mms"
import { security_depths } from "./security_depths.mms"

// Up the stairs from Bloor-Yonge's east platform: Radio Morning's upper
// station as it was, over Line 1 and beside it. The old platform with its
// parked car (towns/subway_upper_station.mms, its tunnel walled off at both
// ends); off its far wall the tiled hallway to the washrooms (women's, and a
// non-binary one across from it) and the pool hall
// (towns/subway_tiled_wing.mms), and the security corridor
// (security_hallway.mms) past the boiler room and down to the security room
// and the missile silo (security_depths.mms).
//
// All in towns/subway_loop_layout.mms's frame, turned half round: its -X (on
// from the stairs) is the station's +X, its lower platform's height Line 1's.
//
// options: name, stop (the station: frame, room, platform_wall), doorway,
// wall_thick, graph, socket, make_room(frame, id, label, contents, region)
// and draw_near(node, rooms) (the line's), line_2 (line_2_crossing's result).
// Returns { stop, layout, to_station(p), to_layout(p) (between the layout's
// coordinates and the station's), room (the security room's place), door,
// turret and buttons (security_hallway's), hallway_room (the corridor's Room),
// platform_room and platform_turrets (the upper platform's Room, and where two
// hang from its ceiling: [{ at, yaw, pitch, arm }]),
// depths (security_depths' result), add_room(id, label, contents, region)
// (in the layout's frame: for the security room, whose monitors watch the
// upper platform, so it draws from there too), way (points on the floors, station coordinates,
// from the platform to the security room), line_2 (the same way back up from
// Line 2: { walk, stairs }), connect(group, address), disconnect() (the
// washrooms' doors and taps) }.
type UpperWingOptions = {
    name: str
    stop: any
    doorway: any
    wall_thick: f32
    graph: any
    socket?: any
    make_room: any
    draw_near: any
    line_2: any
}
// The stairs' middle across the upper platform (layout z), clear of the
// hallways' mouths, and the floor in front of them.
let STAIRS_Z = -45.2
let ARRIVAL = 3.5
// The second washroom's doorway along the tiled hallway.
let SECOND_WASHROOM_Z = -67.2
// The upper platform's turrets, this far in from its corners.
let TURRET_INSET = 2.0

export fn upper_wing(options: UpperWingOptions) -> any {
    let name = options.name
    let stop = options.stop
    let graph = options.graph
    let make_room = options.make_room
    let draw_near = options.draw_near
    let layout = line_security_layout()
    let upper = layout.upper
    let hall = upper.hall
    let dark = subway_dark_surface()

    let rise = -layout.platform.top
    let stairs = upper_stairs({ name = name + "_stairs" wall = stop.platform_wall wall_thick = options.wall_thick
        doorway = options.doorway underside = subway_upper_underside(layout) + rise platform = upper.platform_top + rise })
    let origin = [stairs.hole.x1 + ARRIVAL + hall.min_x, rise, options.doorway.z + STAIRS_Z]
    fn to_station(p: vec3) -> vec3 { return [origin[0] - p[0], origin[1] + p[1], origin[2] - p[2]] }
    fn to_layout(p: vec3) -> vec3 { return [origin[0] - p[0], p[1] - origin[1], origin[2] - p[2]] }
    let frame = T.position(origin[0], origin[1], origin[2]).rotation(0.0, Math.pi, 0.0) { name = name + "_at" }
    stop.frame.attach(frame)

    let half = stairs.hole.half_width
    let station = subway_upper_station(layout, dark, { closed = true
        hole = { x0 = origin[0] - stairs.hole.x1 x1 = origin[0] - stairs.hole.x0 z0 = STAIRS_Z - half z1 = STAIRS_Z + half } })
    let tiled = subway_tiled_wing(layout, dark, { socket = options["socket"] sky_windows = false sign = "Washrooms, pool"
        second_washroom = { sign = "Non-binary" z = SECOND_WASHROOM_Z } })
    let corridor = security_hallway({ name = name + "_security_hallway" layout = layout })
    frame.attach(station.railings)
    frame.attach(tiled.root)

    let stair_room = make_room(stop.frame, stop.id + "_stairs_up", "Stairs up", stairs.root, stairs.region)
    let hall_y = [upper.platform_top - 1.5, upper.ceiling]
    let track_y = [upper.floor - 0.5, upper.ceiling]
    let upper_room = make_room(frame, stop.id + "_upper", "Upper platform", station.view, [
        [(hall.min_x + hall.max_x) / 2.0, (hall_y[0] + hall_y[1]) / 2.0, (hall.min_z + hall.max_z) / 2.0],
        [(hall.max_x - hall.min_x) / 2.0, (hall_y[1] - hall_y[0]) / 2.0, (hall.max_z - hall.min_z) / 2.0], 0.0,
        [[upper.x, (track_y[0] + track_y[1]) / 2.0, (upper.min_z + upper.max_z) / 2.0],
            [(upper.tunnel_max_x - upper.tunnel_min_x) / 2.0, (track_y[1] - track_y[0]) / 2.0, (upper.max_z - upper.min_z) / 2.0], 0.0]])
    let corridor_room = make_room(frame, stop.id + "_security_hallway", "Security corridor", corridor.root, corridor.region)
    corridor_room.attach(corridor.door_root)
    graph.link(stop.room, stair_room)
    graph.link(stair_room, upper_room)
    graph.link(upper_room, corridor_room)
    graph.link(upper_room, tiled.rooms.tiled_hall)
    for pair in tiled.links { graph.link(pair[0], pair[1]) }
    // The platform shows from its stairs and the two halls off it, not from
    // Line 1's; the washrooms and the pool hall from the tiled hallway.
    let tiled_hall = tiled.rooms.tiled_hall
    let platform_shows_from = [stair_room, upper_room, corridor_room, tiled_hall]
    draw_near(station.view, platform_shows_from)
    for holder in tiled.holders.washrooms { draw_near(holder, [tiled_hall, tiled.rooms.washroom, tiled.rooms.second_washroom]) }
    draw_near(tiled.holders.pool, [tiled_hall, tiled.rooms.pool])
    // Built the first time you're in the hallway (the graph loads rooms from
    // two away: too soon).
    on(graph, "RoomChanged", fn(event) {
        if event.to == tiled_hall {
            tiled.build_washrooms()
            tiled.build_pool()
        }
        tiled.room_changed(event.from, event.to)
    })

    let depths = security_depths({ name = name + "_security_depths" layout = layout graph = graph corridor = corridor_room })
    frame.attach(depths.root)

    // On foot to the security room: up the stairs, round to the corridor.
    let way = []
    for point in stairs.walk { way.push(point) }
    let corridor_z = (layout.security.min_z + layout.security.max_z) / 2.0
    let turn_x = hall.min_x + ARRIVAL / 2.0
    for point in [[turn_x, upper.platform_top, STAIRS_Z], [turn_x, upper.platform_top, corridor_z], [hall.min_x - 1.0, upper.platform_top, corridor_z]] {
        way.push(to_station(point))
    }
    for point in corridor.walk { way.push(to_station(point)) }
    return {
        stop = stop layout = layout to_station = to_station to_layout = to_layout
        room = corridor.room door = corridor.door turret = corridor.turret buttons = corridor.buttons
        hallway_room = corridor_room depths = depths
        platform_room = upper_room
        // In the two corners by the hallways' wall, each looking along it past
        // the security corridor's mouth to where the stairs come up.
        platform_turrets = [
            { at = [hall.min_x + TURRET_INSET, upper.ceiling, hall.min_z + TURRET_INSET] yaw = Math.pi - 0.2 pitch = -0.35 arm = 0.0 },
            { at = [hall.min_x + TURRET_INSET, upper.ceiling, hall.max_z - TURRET_INSET / 2.0] yaw = -0.2 pitch = -0.45 arm = 0.0 }
        ]
        add_room = fn(id, label, contents, region) {
            let room = make_room(frame, id, label, contents, region)
            platform_shows_from.push(room)
            return room
        }
        way = way line_2 = { walk = options.line_2.walk stairs = options.line_2.stairs }
        connect = tiled.connect disconnect = tiled.disconnect
    }
}

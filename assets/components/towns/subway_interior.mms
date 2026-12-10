import { room_graph, room_box } from "../room_graph.mms"
import { room_graph_map } from "../room_graph_map.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"
import { subway_loop_stations } from "./subway_loop_stations.mms"
import { subway_loop_security } from "./subway_loop_security.mms"
import { subway_loop_boiler_room } from "./subway_loop_boiler_room.mms"
import { subway_security_vent } from "./subway_security_vent.mms"
import { subway_loop_silo, subway_silo_plan } from "./subway_loop_silo.mms"

// The Subway Station's inside, as one piece for any scene: the lower and
// upper stations with the stairwell between them (subway_loop_stations),
// the security wing (corridor, security room, tiled hallway, washroom, pool
// hall; subway_loop_security) with its ceiling cameras round the stations,
// the boiler room, and the crawl-through vent between the security room and
// the boiler room. All of it is placed by subway_loop_layout.
//
// Inside, a room graph (room_graph.mms) draws only your room and the rooms
// next to it. Rooms keep their state and collision while not drawn. Each
// station camera draws with its station's room. While the scope looks
// through a camera, its station loads as if you were there; a capture keeps
// it drawn for CAPTURE_HOLD seconds.
//
// options:
//   layout (subway_loop_layout()), dark (the walls' material,
//   subway_dark_surface()), player (make_rooftop_player's result), control
//   (subway_control_state, with at least one turret per camera), socket,
//   rank (the grab rank), bind_item(item) (points the local pointers at a
//   grabbable: the vent grates);
//   camera_rooms (optional): each camera's room id, or null for none
//     (default ["lower", "lower", "upper", null]);
//   frame (optional): parent for local geometry, cameras and room zones.
//     Supply local_point(world_point) to find rooms in that frame.
//   security (optional): more of subway_loop_security's options
//     (extra_targets, player_alive, on_turret_hit_ray, on_rocket_explosion,
//     on_local_shot, monitor_static);
//   lower (optional): more of the lower room: { views, zones };
//   rooms (optional): more rooms, [{ id, views, zones }];
//   links (optional): more links, [[a, b]];
//   inner (optional): more drawing under the interior's root (its tunnels);
//   map (optional): the security room's map, room_graph_map's options
//     without doors (labels, colors, plan, plan_lines, areas, lines, name,
//     width, height, title, tracked);
//   silo (optional: { sky }): the rocket silo behind the security room
//     (subway_loop_silo), in through a branch of the vent or a hall from
//     the security room behind a third blast door (the control state needs
//     it: a third door, { timed = false shut = true } to start locked).
//     Its top room is "silo_top"; the graph tells the silo when you're
//     there (its sky glow shows until then).
// Zones are [name, x0, x1, y0, y1, z0, z1] boxes.
// The scene starts the graph (graph.start(id)) once it's ready.
// Returns { root (the drawing: switch it with set_rendered), stations,
// security, boiler, vent, vent_grates, silo (or null), graph, links (to
// connect and disconnect with the peer), room_map, camera_rooms }.
let CAPTURE_HOLD = 5.0

export fn subway_interior(options) {
    let layout = options.layout
    let control = options.control
    let frame = options["frame"]
    let camera_rooms = options["camera_rooms"]
    if camera_rooms == null { camera_rooms = ["lower", "lower", "upper", null] }
    let links = []
    let stations = subway_loop_stations(layout, options.dark)
    let rooms_ref = { graph = null }
    // While the headset looks through a camera, its station and the rooms
    // next to it load as if you were there.
    fn scope_view(index) {
        let graph = rooms_ref.graph
        if !graph { return }
        let id = null
        if index >= 0 && index < len(camera_rooms) { id = camera_rooms[index] }
        graph.view_from(id)
    }

    // The vent; its grates move for both players: whoever grabs one streams
    // its pose.
    let silo_plan = null
    if options["silo"] { silo_plan = subway_silo_plan(layout) }
    let vent = subway_security_vent(layout, silo_plan)
    vent.root
    if frame { frame.attach(vent.root) }
    let vent_grates = []
    for i in range(len(vent.grates)) {
        let grate = shared_grabbable({ socket = options.socket rank = options.rank name = "subway.vent.grate." + i target = vent.grates[i] })
        grate.root
        if frame { frame.attach(grate.root) }
        if options["bind_item"] { options.bind_item(grate) }
        links.push(grate)
        vent_grates.push(grate)
    }

    let security_options = {}
    if options["security"] {
        for key in ["camera_specs", "mitten_spawner", "extra_targets", "player_alive", "on_turret_hit_ray",
            "on_rocket_explosion", "on_local_shot", "monitor_static"] {
            if options.security[key] != null { security_options[key] = options.security[key] }
        }
    }
    security_options.control = control
    security_options.socket = options.socket
    security_options.on_scope_view = scope_view
    security_options.room_vent = vent.room_opening
    if silo_plan {
        security_options.room_side_door = silo_plan.room_door
        security_options.extra_doors = [silo_plan.door_spec]
    }
    security_options.camera_rooms = camera_rooms
    security_options.locate = fn(point) {
        if !rooms_ref.graph { return null }
        return rooms_ref.graph.locate(point)
    }
    // A camera that sees someone captures every 2 s, but only while the
    // security room is drawn (no one else sees the monitors); its station
    // stays drawn a moment for the capture.
    security_options.on_camera_sighting = fn(index) {
        let graph = rooms_ref.graph
        if !graph || !graph.loaded("security_room") { return false }
        if index < len(camera_rooms) && camera_rooms[index] != null { graph.hold(camera_rooms[index], CAPTURE_HOLD) }
        return true
    }
    let security = subway_loop_security(layout, options.dark, options.player, security_options)
    links.push(security)
    // Each station camera draws with its station (the room graph hides it
    // with the room); it keeps watching either way.
    let camera_views = { lower = stations.lower upper = stations.upper }
    for i in range(len(camera_rooms)) {
        let id = camera_rooms[i]
        if id != null && camera_views[id] && i < len(security.camera_spots) { camera_views[id].attach(security.camera_spots[i]) }
    }

    let stations_root = stations.root
    let security_root = security.root
    let boiler = subway_loop_boiler_room(layout, { west_vent = vent.boiler_opening })
    let boiler_root = boiler.root
    let inner = options["inner"]
    if inner == null { inner = [] }
    let silo = null
    if silo_plan {
        silo = subway_loop_silo(layout, options.silo)
        inner.push(silo.root)
    }
    let interior = T {
        name = "subway_interior"
        for part in inner { part }
        stations_root
        security_root
        boiler_root
    }
    interior
    if frame { frame.attach(interior) }

    // Rooms, linked as they connect, each drawn only while it's your room
    // or one link from it (your room: the one whose zone you entered last
    // and are still in; between zones you stay where you were). The
    // stairwell is a room of its own between the stations; blast doors and
    // vent grates draw while either room they stand between is
    // (draw_with); collision stays everywhere.
    let graph = room_graph({ player = options.player.root load_distance = 1 local_point = options["local_point"] })
    rooms_ref.graph = graph
    let upper = layout.upper
    let room_zones = T { name = "subway_room_zones" }
    room_zones
    if frame { frame.attach(room_zones) }
    fn room_zone(box) {
        let one = room_box(box[0], box[1], box[2], box[3], box[4], box[5], box[6])
        room_zones.attach(one.spot)
        return one.zone
    }
    fn zones_of(boxes) {
        let out = []
        for box in boxes { out.push(room_zone(box)) }
        return out
    }
    let hall = layout.hall
    let stairwell = layout.stairwell
    let lower_views = [stations.lower]
    let lower_boxes = [["subway_lower_room_zone", hall.min_x, hall.max_x, -1.0, layout.tunnel.height, hall.min_z, hall.max_z]]
    if options["lower"] {
        if options.lower["views"] { for view in options.lower.views { lower_views.push(view) } }
        if options.lower["zones"] { for box in options.lower.zones { lower_boxes.push(box) } }
    }
    graph.room({ id = "lower" views = lower_views zones = zones_of(lower_boxes) })
    graph.room({ id = "stairwell" views = [stations.stairwell] zones = zones_of([
        ["subway_stairwell_room_zone", stairwell.min_x, stairwell.max_x, -1.0, upper.platform_top + 0.5, stairwell.min_z, stairwell.max_z],
    ]) })
    graph.room({ id = "upper" views = [stations.upper] zones = zones_of([
        ["subway_upper_room_zone", upper.hall.min_x, upper.hall.max_x, upper.platform_top - 1.5, upper.ceiling,
            upper.hall.min_z, upper.hall.max_z],
        ["subway_upper_tunnel_room_zone", upper.tunnel_min_x, upper.tunnel_max_x, upper.floor - 0.5, upper.ceiling,
            upper.min_z, upper.max_z],
    ]) })
    if options["rooms"] {
        for spec in options.rooms { graph.room({ id = spec.id views = spec.views zones = zones_of(spec.zones) }) }
    }
    for spec in security.rooms { graph.room(spec) }
    for spec in boiler.rooms { graph.room(spec) }
    graph.room(vent.room)
    for pair in [["lower", "stairwell"], ["stairwell", "upper"], ["upper", "corridor"], ["upper", "tiled_hall"],
        ["corridor", "boiler_hall"], ["security_room", "vent"], ["vent", "boiler"]] { graph.link(pair[0], pair[1]) }
    if options["links"] {
        for pair in options.links { graph.link(pair[0], pair[1]) }
    }
    for pair in security.links { graph.link(pair[0], pair[1]) }
    for pair in boiler.links { graph.link(pair[0], pair[1]) }
    if silo {
        for spec in silo.rooms { graph.room(spec) }
        for pair in silo.links { graph.link(pair[0], pair[1]) }
        graph.on_change(fn(current) { silo.set_sky_glow(current != "silo_top") })
    }
    // What stands between two rooms draws while either is loaded: the blast
    // doors, and the vent's grates (the security end in the security room's
    // back wall, the boiler end in the boiler room's west wall).
    for part in security.door_parts { graph.draw_with(part.node, part.rooms) }
    if len(vent_grates) > 0 { graph.draw_with(vent_grates[0].root, ["security_room", "vent"]) }
    if len(vent_grates) > 1 { graph.draw_with(vent_grates[1].root, ["boiler", "vent"]) }
    // A capture from a camera keeps its station drawn a little while.
    control.listen(fn(kind, index) {
        if kind != "capture" || index >= len(camera_rooms) { return }
        let id = camera_rooms[index]
        if id != null { graph.hold(id, CAPTURE_HOLD) }
    })

    // The security room's map of the room graph, on its right-hand wall,
    // updated only while the security room is loaded.
    let map_ref = { map = null }
    fn follow_security_room(id) {
        if map_ref.map { map_ref.map.set_active(graph.loaded("security_room")) }
    }
    let room_map = null
    if options["map"] {
        let map_options = {}
        for key in ["labels", "colors", "plan", "plan_lines", "areas", "lines", "name", "width", "height", "title", "tracked",
            "grabbable", "highlight_current"] {
            if options.map[key] != null { map_options[key] = options.map[key] }
        }
        map_options.doors = security.map_doors
        room_map = room_graph_map(graph, map_options)
        security.map_slot.attach(room_map)
        security.attach_door_map(room_map)
        map_ref.map = room_map
        graph.on_change(follow_security_room)
        follow_security_room(graph.current())
    }

    return { root = interior stations = stations security = security boiler = boiler vent = vent vent_grates = vent_grates silo = silo
        graph = graph links = links room_map = room_map camera_rooms = camera_rooms }
}

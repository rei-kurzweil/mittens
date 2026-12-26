import { room_box } from "../room_graph.mms"
import { room_graph_map } from "../room_graph_map.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"
import { subway_loop_stations } from "./subway_loop_stations.mms"
import { subway_loop_security } from "./subway_loop_security.mms"
import { subway_loop_boiler_room } from "./subway_loop_boiler_room.mms"
import { subway_security_vent } from "./subway_security_vent.mms"
import { subway_silo_vent } from "./subway_silo_vent.mms"
import { subway_loop_silo, subway_silo_plan } from "./subway_loop_silo.mms"

// The Subway Station's inside, as one piece for any scene: the lower and
// upper stations with the stairwell between them (subway_loop_stations),
// the security wing (corridor, security room, tiled hallway, washroom, pool
// hall; subway_loop_security) with its ceiling cameras round the stations,
// the boiler room, and the crawl-through vent between the security room and
// the boiler room. All of it is placed by subway_loop_layout.
//
// Inside, a native RoomGraph draws only your room and the rooms next to it. Rooms keep their state and collision while not drawn. Each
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
//   security (optional): more of subway_loop_security's options
//     (extra_targets, player_alive, on_turret_hit_ray, on_rocket_explosion,
//     on_local_shot, monitor_static, extra_monitor);
//   on_feed_use(kind, index) (optional): a camera's feed is about to be
//     seen: kind "view" when the headset goes into feed index (-1 when it
//     comes out), "capture" when it captures (so the scene can draw what
//     that camera sees, e.g. the outside from a roof camera);
//   lower (optional): more of the lower room: { zones, contents (nodes in
//     the interior's frame, moved under the lower room) };
//   rooms (optional): more rooms, [{ id, zones, views }] (each a Room named
//     id; it adopts its one view, keeping the view's frame);
//   links (optional): more links, [[a, b]] by room name;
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
// The camera's position picks the room; a scene can also set it
// (graph.set_current(rooms.outside), say).
// Returns { root (the drawing: switch it with set_rendered), stations,
// security, boiler, vent, vent_grates, silo (or null), graph (the
// RoomGraph), rooms ({ name: Room }), name_of(room) (its name, or null),
// links (to connect and disconnect with the peer), room_map ({ map }, the map once built a couple of frames in),
// camera_rooms }.
let CAPTURE_HOLD = 5.0

type SubwayInteriorOptions = {
    layout: any
    dark: any
    player: any
    control: any
    socket: any
    rank: any
    bind_item?: any
    camera_rooms?: any   // default ["lower", "lower", "upper", null]
    frame?: any
    security?: any
    on_feed_use?: any
    lower?: { zones?: any, contents?: any }
    rooms?: any
    links?: any
    inner?: any   // default []
    map?: any
    silo?: any
}

export fn subway_interior(options: SubwayInteriorOptions) -> any {
    let layout = options.layout
    let control = options.control
    let frame = options["frame"]
    let camera_rooms = options["camera_rooms"]
    if camera_rooms == null { camera_rooms = ["lower", "lower", "upper", null] }
    let links = []
    let stations = subway_loop_stations(layout, options.dark)
    // Rooms by name, and [{ name, room }] to find a room's name.
    let rooms_ref = { graph = null by_name = {} named = [] }
    fn name_of(room: any) -> any {
        if room == null { return null }
        for entry in rooms_ref.named { if entry.room == room { return entry.name } }
        return null
    }
    fn camera_room(index: f32) -> any {
        if index < 0 || index >= len(camera_rooms) || camera_rooms[index] == null { return null }
        return rooms_ref.by_name[camera_rooms[index]]
    }
    // While the headset looks through a camera, its station and the rooms
    // next to it load as if you were there.
    fn scope_view(index: f32) {
        if options["on_feed_use"] { options.on_feed_use("view", index) }
        let graph = rooms_ref.graph
        if !graph { return }
        graph.view_from(camera_room(index))
    }

    // The grates move for both players: whoever grabs one streams its pose.
    let silo_plan = null
    if options["silo"] { silo_plan = subway_silo_plan(layout) }
    fn attach_vent(duct: any, name: str) -> any {
        duct.root
        if frame { frame.attach(duct.root) }
        let grates = []
        for i in range(len(duct.grates)) {
            let grate = shared_grabbable({ socket = options.socket rank = options.rank name = name + i target = duct.grates[i] })
            grate.root
            if frame { frame.attach(grate.root) }
            if options["bind_item"] { options.bind_item(grate) }
            links.push(grate)
            grates.push(grate)
        }
        return grates
    }
    let vent = subway_security_vent(layout)
    let vent_grates = attach_vent(vent, "subway.vent.grate.")
    let silo_vent = null
    let silo_grates = []
    let boiler_options = { west_vent = vent.boiler_opening }
    if silo_plan {
        silo_vent = subway_silo_vent(silo_plan.vent, true)
        silo_grates = attach_vent(silo_vent, "subway.silo.vent.grate.")
        boiler_options.north_vent = silo_plan.vent.boiler_opening
    }

    let security_options = {}
    if options["security"] {
        for key in ["camera_specs", "mitten_spawner", "extra_targets", "player_alive", "on_turret_hit_ray",
            "on_rocket_explosion", "on_local_shot", "monitor_static", "extra_monitor"] {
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
    // A point's room by name (the turrets compare names).
    security_options.locate = fn(point) {
        if !rooms_ref.graph { return null }
        return name_of(rooms_ref.graph.locate(point))
    }
    // A camera that sees someone captures every 2 s, but only while the
    // security room is drawn (no one else sees the monitors); its station
    // stays drawn a moment for the capture.
    security_options.on_camera_sighting = fn(index) {
        let graph = rooms_ref.graph
        if !graph || !graph.loaded(rooms_ref.by_name["security_room"]) { return false }
        let room = camera_room(index)
        if room { graph.hold(room, CAPTURE_HOLD) }
        if options["on_feed_use"] { options.on_feed_use("capture", index) }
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
    let boiler = subway_loop_boiler_room(layout, boiler_options)
    let boiler_root = boiler.root
    let inner = options["inner"]
    if inner == null { inner = [] }
    let silo = null
    if silo_plan {
        silo = subway_loop_silo(silo_plan, options.silo)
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
    // or one link from it (a native RoomGraph: your room is the one whose
    // region the camera entered last and is still in; between regions you
    // stay where you were). The stairwell is a room of its own between the
    // stations; blast doors and vent grates are link parts, drawn while
    // either room they stand between is; collision stays everywhere.
    let graph = RoomGraph.load_distance(1) { name = "subway_room_graph" }
    graph
    rooms_ref.graph = graph
    let by_name = rooms_ref.by_name
    fn add_room(name: str, room: any) {
        by_name[name] = room
        rooms_ref.named.push({ name = name room = room })
    }
    let upper = layout.upper
    let room_zones = T { name = "subway_room_zones" }
    room_zones
    if frame { frame.attach(room_zones) }
    fn room_zone(box: any) -> any {
        let one = room_box(box[0], box[1], box[2], box[3], box[4], box[5], box[6])
        room_zones.attach(one.spot)
        return one.zone
    }
    fn zones_of(boxes: any) -> any {
        let out = []
        for box in boxes { out.push(room_zone(box)) }
        return out
    }
    let hall = layout.hall
    let stairwell = layout.stairwell
    let lower_boxes = [["subway_lower_room_zone", hall.min_x, hall.max_x, -1.0, layout.tunnel.height, hall.min_z, hall.max_z]]
    if options["lower"] && options.lower["zones"] {
        for box in options.lower.zones { lower_boxes.push(box) }
    }
    // The stations' views move under their rooms (still under the
    // stations' root, so they stay put).
    let lower_room = Room.region(zones_of(lower_boxes)) {
        name = "lower"
        stations.lower
    }
    if options["lower"] && options.lower["contents"] {
        for node in options.lower.contents { lower_room.attach(node) }
    }
    let stairwell_room = Room.region(zones_of([
        ["subway_stairwell_room_zone", stairwell.min_x, stairwell.max_x, -1.0, upper.platform_top + 0.5, stairwell.min_z, stairwell.max_z],
    ])) {
        name = "stairwell"
        stations.stairwell
    }
    let upper_room = Room.region(zones_of([
        ["subway_upper_room_zone", upper.hall.min_x, upper.hall.max_x, upper.platform_top - 1.5, upper.ceiling,
            upper.hall.min_z, upper.hall.max_z],
        ["subway_upper_tunnel_room_zone", upper.tunnel_min_x, upper.tunnel_max_x, upper.floor - 0.5, upper.ceiling,
            upper.min_z, upper.max_z],
    ])) {
        name = "upper"
        stations.upper
    }
    for room in [lower_room, stairwell_room, upper_room] { stations_root.attach(room) }
    add_room("lower", lower_room)
    add_room("stairwell", stairwell_room)
    add_room("upper", upper_room)
    if options["rooms"] {
        for spec in options.rooms {
            let extra = Room.region(zones_of(spec.zones)) { name = spec.id }
            let views = spec["views"]
            if views && len(views) == 1 { extra.adopt(views[0]) }
            else {
                interior.attach(extra)
                if views { for view in views { extra.attach(view) } }
            }
            add_room(spec.id, extra)
        }
    }
    for name in ["corridor", "security_room", "tiled_hall", "washroom", "pool"] { add_room(name, security.rooms[name]) }
    for name in ["boiler_hall", "boiler"] { add_room(name, boiler.rooms[name]) }
    add_room("vent", vent.room)
    if silo {
        add_room("silo_vent", silo_vent.room)
        for name in ["silo_hall", "silo", "silo_top"] { add_room(name, silo.rooms[name]) }
    }
    fn link_names(a: str, b: str) {
        if by_name[a] && by_name[b] { graph.link(by_name[a], by_name[b]) }
        else { print("[subway_interior] unknown room in link " + a + " - " + b) }
    }
    for pair in [["lower", "stairwell"], ["stairwell", "upper"], ["upper", "corridor"], ["upper", "tiled_hall"],
        ["corridor", "boiler_hall"], ["security_room", "vent"], ["vent", "boiler"]] { link_names(pair[0], pair[1]) }
    if options["links"] {
        for pair in options.links { link_names(pair[0], pair[1]) }
    }
    for pair in security.links { graph.link(pair[0], pair[1]) }
    for pair in boiler.links { graph.link(pair[0], pair[1]) }
    if silo {
        for pair in silo.links { graph.link(pair[0], pair[1]) }
        for join in silo.joins { graph.link(by_name[join.to], join.room) }
        graph.link(by_name["silo"], silo_vent.room, silo_grates[0].root)
        graph.link(by_name["boiler"], silo_vent.room, silo_grates[1].root)
        let silo_top = by_name["silo_top"]
        on(graph, "RoomChanged", fn(event) { silo.set_sky_glow(event.to != silo_top) })
    }
    // The washroom's mirror follows your room.
    on(graph, "RoomChanged", fn(event) { security.room_changed(event.from, event.to) })
    // What stands between two rooms draws while either is loaded: the blast
    // doors, and the vent's grates (the security end in the security room's
    // back wall, the boiler end in the boiler room's west wall).
    for part in security.door_parts {
        let a = by_name[part.rooms[0]]
        let b = by_name[part.rooms[1]]
        if a && b { graph.link(a, b, part.node) }
    }
    graph.link(by_name["security_room"], vent.room, vent_grates[0].root)
    graph.link(by_name["boiler"], vent.room, vent_grates[1].root)
    // A capture from a camera keeps its station drawn a little while.
    control.listen(fn(kind, index) {
        if kind != "capture" { return }
        let room = camera_room(index)
        if room { graph.hold(room, CAPTURE_HOLD) }
        if options["on_feed_use"] { options.on_feed_use("capture", index) }
    })

    // The security room's map of the room graph, on its right-hand wall,
    // updated only while the security room is loaded. Built two frames in:
    // graph.rooms() measures each room from its region zones' world boxes,
    // which aren't there while the scene is still being built (the plan then
    // had no rooms, only their names and the door buttons).
    let room_map = { map = null }
    if options["map"] {
        let map_options = {}
        for key in ["labels", "colors", "plan", "plan_lines", "areas", "lines", "name", "width", "height", "title", "tracked",
            "grabbable", "highlight_current"] {
            if options.map[key] != null { map_options[key] = options.map[key] }
        }
        map_options.doors = security.map_doors
        let security_room = by_name["security_room"]
        let wait = { frames = 0 tick = null }
        wait.tick = on(world, "FrameTick", fn(event) {
            wait.frames = wait.frames + 1
            if wait.frames < 2 { return }
            wait.tick.remove()
            let map = room_graph_map(graph, map_options)
            room_map.map = map
            security.map_slot.attach(map)
            security.attach_door_map(map)
            map.set_active(security_room.loaded())
            on(security_room, "RoomLoaded", fn(event) { map.set_active(event.loaded) })
        })
    }

    return { root = interior stations = stations security = security boiler = boiler vent = vent vent_grates = vent_grates silo = silo
        graph = graph rooms = by_name name_of = name_of links = links room_map = room_map camera_rooms = camera_rooms }
}

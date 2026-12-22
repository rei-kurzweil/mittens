import { radio_tower_line } from "./radio_tower_line.mms"
import { radio_tower_station_add_silo, radio_tower_station_bounds, radio_tower_station_shell } from "./radio_tower_station_shell.mms"
import { subway_control_state } from "./towns/subway_control_state.mms"
import { subway_interior } from "./towns/subway_interior.mms"
import { subway_loop_layout } from "./towns/subway_loop_layout.mms"
import { subway_dark_surface } from "./towns/subway_loop_terrain.mms"
import { radio_morning_road } from "./radio_morning_road.mms"
import { radio_morning_side_street } from "./radio_morning_side_street.mms"
import { radio_tower_rocket_cabinet } from "./radio_tower_rocket_cabinet.mms"
import { EQUIPMENT_HIDE } from "./radio_tower_armory.mms"
import { emissive_surface } from "./materials/emissive_surface.mms"
import { gaussian_glow_material, glow_rect } from "./materials/glow_splat.mms"

// The roof turret: a rocket turret on the lower hall block's roof, on a
// short post toward the spawn side, watching the spawn (camera and feed 3,
// on the security room's fourth monitor, by the doorway). In Simple it
// stands instead on the lower line's west tunnel mouth, looking west along
// the track toward the halt, so the spawn is behind it. It fires the fast
// silver rounds, at most one every ROOF_ROCKET_SECONDS; options.on_turret_rocket(point,
// turret) gets their explosions (turret: the control state's, for who it
// may hit). While the headset is in it, or for ROOF_CAPTURE_SECONDS after
// it captures, the outside draws even from inside the building
// (options.exterior_drawn(on), and outside_view() for what else hides).
let ROOF_CAMERA = 3
let ROOF_ROCKET_SECONDS = 2.0
let ROOF_POST = 1.1
let ROOF_CAPTURE_SECONDS = 0.5
// Feet this close under a volume's top are standing on its roof, outside.
let ROOF_STAND = 0.3
// Simple: the road, the spawn platform and everything on it stand this far
// along z from where the other Radio Tower scenes have them (away from the
// station). radio_tower_scene shifts the spawn's side to match.
export let SIMPLE_SPAWN_SHIFT: f32 = -30.0
// Round the silo's mouth, on or over the shaft's top, out to this far past
// its collar and from SILO_APPROACH_BELOW under the mouth to
// SILO_APPROACH_ABOVE over it, the silo's top room is current (its shaft
// loads, the outside stays), so dropping in doesn't pop it in.
let SILO_APPROACH = 8.0
let SILO_APPROACH_BELOW = 2.0
let SILO_APPROACH_ABOVE = 10.0
// Simple: the lower line's track runs on this far west past the halt
// (no train goes there; its trestle and rails switch their own detail).
let WEST_RUN = 200.0

type RadioTowerStationOptions = {
    player: any
    socket: any
    host: bool
    rank: f32
    exterior: any
    morning?: bool
    simple?: bool
    bind_item?: any
    on_local_shot?: any
    raider_targets?: any
    on_turret_hit_ray?: any
    on_turret_rocket?: any
    exterior_drawn?: any
    exterior_visible?: any
}

export fn radio_tower_station(options: RadioTowerStationOptions) -> any {
    let lower_y = 2.5
    let layout = subway_loop_layout()
    let lower_z = -layout.straight_z
    // Run the upper tunnel to its trestle, with a short stub at the other end.
    layout.upper.min_z = -77.0
    layout.upper.max_z = -35.0
    let upper_x = -layout.upper.x
    // The rocket silo behind the security room (subway_loop_silo) joins the
    // building's masses, its mouth open in the roof.
    let fit = radio_tower_station_add_silo(radio_tower_station_bounds(layout), layout)
    let shell = radio_tower_station_shell(fit, layout)
    // While the outside is unloaded, the openings out of the building (the
    // lower platform's tunnel mouths, the upper tunnel's end) show a white
    // card a little beyond them, as the outside is brighter than inside,
    // not the black clear colour, and a slightly blue rectangular glow
    // (glow_rect) just inside, round the opening.
    let exit_material = emissive_surface()
    let exit_glow = gaussian_glow_material(1.0)
    let EXIT_GLOW = [0.78, 0.87, 1.0, 0.8]
    let EXIT_GLOW_RADIUS = 1.2
    // center: the opening's middle; inward: the unit axis into the building;
    // width, height: the opening's size across it (width along local X
    // once turned by yaw so local Z points inward).
    fn exit_card(center: vec3, inward: vec3, yaw: f32, width: f32, height: f32) -> any {
        let card = [center[0] - inward[0] * 0.5, center[1], center[2] - inward[2] * 0.5]
        let glow = [center[0] + inward[0] * 0.3, center[1], center[2] + inward[2] * 0.3]
        return T {
            T.position(card[0], card[1], card[2]).rotation(0.0, yaw, 0.0).scale(width, height, 0.02) {
                R.cube() { exit_material Raycastable.disabled() C.rgba(1.0, 1.0, 1.0, 1.0) Emissive.on() }
            }
            T.position(glow[0], glow[1], glow[2]).rotation(0.0, yaw, 0.0) {
                exit_glow
                Raycastable.disabled()
                glow_rect(width, height, EXIT_GLOW_RADIUS, EXIT_GLOW)
            }
        }
    }
    let tunnel_width = layout.tunnel.half_width * 2.0
    let upper_width = layout.upper.tunnel_max_x - layout.upper.tunnel_min_x
    let upper_height = layout.upper.ceiling - layout.upper.floor
    let exit_cards = T {
        name = "radio_tower_station_exit_cards"
        exit_card([fit.east_end, layout.tunnel.height / 2.0, layout.straight_z], [1.0, 0.0, 0.0],
            Math.pi / 2.0, tunnel_width, layout.tunnel.height)
        exit_card([fit.west_end, layout.tunnel.height / 2.0, layout.straight_z], [-1.0, 0.0, 0.0],
            Math.pi / 2.0, tunnel_width, layout.tunnel.height)
        exit_card([(layout.upper.tunnel_min_x + layout.upper.tunnel_max_x) / 2.0,
            (layout.upper.floor + layout.upper.ceiling) / 2.0, fit.tunnel.min[2]], [0.0, 0.0, 1.0],
            0.0, upper_width, upper_height)
    }
    exit_cards.set_rendered(false)
    // From outside, a dark film just inside each opening (the tunnel mouths,
    // the upper tunnel's end) and under the silo's mouth keeps the inside
    // looking dark, as subway-station.mms does: transparent black sheets
    // easing out within FILM_FADE metres of the nearest opening (so you see
    // in once you're at it), and hidden while you're inside.
    let FILM_ALPHA = 0.8
    let FILM_FADE = 20.0
    let film_openings = []
    fn film(center: vec3, inward: vec3, yaw: f32, width: f32, height: f32) -> any {
        film_openings.push(center)
        let at = [center[0] + inward[0] * 1.3, center[1], center[2] + inward[2] * 1.3]
        return T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0).scale(width, height, 0.02) {
            R.cube() { Raycastable.disabled() C.rgba(0.0, 0.0, 0.0, FILM_ALPHA) }
        }
    }
    let silo = layout.silo
    let silo_half = silo.radius + 0.42
    film_openings.push([silo.x, silo.top, silo.z])
    let films = T {
        name = "radio_tower_station_films"
        film([fit.east_end, layout.tunnel.height / 2.0, layout.straight_z], [1.0, 0.0, 0.0],
            Math.pi / 2.0, tunnel_width, layout.tunnel.height)
        film([fit.west_end, layout.tunnel.height / 2.0, layout.straight_z], [-1.0, 0.0, 0.0],
            Math.pi / 2.0, tunnel_width, layout.tunnel.height)
        film([(layout.upper.tunnel_min_x + layout.upper.tunnel_max_x) / 2.0,
            (layout.upper.floor + layout.upper.ceiling) / 2.0, fit.tunnel.min[2]], [0.0, 0.0, 1.0],
            0.0, upper_width, upper_height)
        // Under the collar (0.3 thick), over the whole mouth.
        T.position(silo.x, silo.top - 0.35, silo.z).scale(2.0 * silo_half, 0.02, 2.0 * silo_half) {
            R.cube() { Raycastable.disabled() C.rgba(0.0, 0.0, 0.0, FILM_ALPHA) }
        }
    }
    let film_sheets = films.query_all("renderable")
    let film_state = { alpha = -1.0 }
    // point: the viewer, in this frame's coordinates; inside: in the building.
    fn update_films(point: vec3, inside: bool) {
        let alpha = 0.0
        if !inside {
            let nearest = 1000.0
            for opening in film_openings {
                let d = [point[0] - opening[0], point[1] - opening[1], point[2] - opening[2]]
                nearest = Math.min(nearest, Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]))
            }
            let t = Math.clamp((nearest - 2.0) / (FILM_FADE - 2.0), 0.0, 1.0)
            alpha = Math.floor(FILM_ALPHA * t * t * (3.0 - 2.0 * t) * 20.0 + 0.5) / 20.0
        }
        if alpha == film_state.alpha { return }
        if (alpha > 0.0) != (film_state.alpha > 0.0) || film_state.alpha < 0.0 { films.set_rendered(alpha > 0.0) }
        film_state.alpha = alpha
        for sheet in film_sheets { sheet.set_color([0.0, 0.0, 0.0, alpha]) }
    }
    let frame = T.position(0.0, lower_y, 0.0).rotation(0.0, Math.pi, 0.0) {
        name = "radio_tower_station_interior_frame"
        shell.root
        exit_cards
        films
    }
    frame
    fn local_point(point: vec3) -> vec3 { return [-point[0], point[1] - lower_y, -point[2]] }
    fn world_point(point: vec3) -> vec3 { return [-point[0], point[1] + lower_y, -point[2]] }
    // In Morning the lower line starts at an outdoor halt about 100 m west
    // of the spawn, long enough for the stopped train (its west end stop),
    // with the pickup road ending at its parking lot.
    let line_start = -100.0
    let line_end = 100.0
    let halt = null
    let road = null
    let side_street = null
    if options["morning"] {
        line_start = -120.0
        halt = [line_start + 1.0, line_start + 30.0]
        // Simple has no towers or ring blocks by the road (full width), its
        // road and spawn are 30 m further from the station, and the crossing
        // across from the lot is a four-way in place of the side street.
        let simple = options["simple"] == true
        let road_shift = 0.0
        if simple { road_shift = SIMPLE_SPAWN_SHIFT }
        road = radio_morning_road({ track_z = lower_z platform_top = lower_y + layout.platform.top
            halt_x0 = halt[0] halt_x1 = halt[1] narrow = !simple shift_z = road_shift crossing = simple })
        options.exterior.attach(road.root)
        if !simple {
            // Two apartment blocks on a street across from the lot.
            side_street = radio_morning_side_street({ junction = road.side_street.junction
                road_half = road.side_street.road_half player = options.player.root socket = options.socket })
            options.exterior.attach(side_street.root)
        }
    }
    let clear = null
    if halt { clear = [0.0, halt[1] - line_start + 6.0] }
    let lower = radio_tower_line({ at = [line_start, lower_y, lower_z] length = line_end - line_start
        station = -line_start inside = [-fit.west_end - line_start, -fit.east_end - line_start] clear = clear
        socket = options.socket host = options.host recharge = true })
    lower.root
    lower.train.root
    let upper = radio_tower_line({ name = "radio_tower_upper_line"
        at = [upper_x, lower_y + layout.upper.floor, -layout.upper.min_z] length = 100.0 yaw = 0.0 run_train = false recharge = true })
    upper.root
    // Simple: the track on west past the halt, without a train.
    let west = null
    if options["simple"] == true && halt {
        west = radio_tower_line({ name = "radio_tower_west_line" at = [line_start - WEST_RUN, lower_y, lower_z]
            length = WEST_RUN run_train = false recharge = true })
        options.exterior.attach(west.root)
    }

    let max_mittens = 0
    if road { max_mittens = 4 }
    let control = subway_control_state({ socket = options.socket host = options.host
        // The stairwell's, the security room's, and the silo hall's (locked
        // until opened from the wall map).
        doors = [{ timed = false }, { timed = false }, { timed = false shut = true }] cameras = 4 monitors = 4 max_mittens = max_mittens })
    control.root
    let hall = layout.hall
    let cameras = [
        { label = "Lower west" position = [hall.max_x - 4.0, layout.tunnel.height, layout.platform.min_z + 1.5]
            yaw = Math.pi / 2.0 pitch = -0.35 gun = "pistol" },
        { label = "Lower east" position = [hall.min_x + 3.0, layout.tunnel.height, layout.straight_z - 2.0]
            yaw = -Math.pi / 2.0 pitch = -0.35 gun = "pistol" },
        { label = "Upper platform" position = [layout.upper.hall.min_x + 2.0, layout.upper.ceiling, layout.upper.hall.min_z + 2.0]
            yaw = -2.68 pitch = -0.4 gun = "pistol" },
        // Above the station's south edge (frame +Z is world -Z, toward the
        // spawn about 26 m off and 9 m down), over the ring blocks between.
        { label = "Roof" position = [-4.5, layout.upper.floor + 0.12 + ROOF_POST, hall.max_z - 0.5]
            yaw = Math.pi pitch = -0.33 gun = "rocket" fast_rocket = true rocket_cooldown = ROOF_ROCKET_SECONDS post = ROOF_POST
            // Out in the open, it takes twice the damage of the indoor ones.
            health_scale = 2.0 },
    ]
    if options["simple"] == true {
        // On the west tunnel mouth's roof, over the track, a metre in from
        // its end, facing out along it (frame +X is world west: yaw -pi/2).
        let roof = cameras[ROOF_CAMERA]
        roof.label = "West entrance"
        roof.position = [fit.west_end - 1.0, layout.tunnel.height + 0.4 + ROOF_POST, layout.straight_z]
        roof.yaw = -Math.pi / 2.0
        roof.pitch = -0.12
    }
    // The sky the silo's mouth glows with until you reach its top.
    let sky_glow = [0.55, 0.50, 0.85]
    if options["morning"] { sky_glow = [0.82, 0.89, 1.0] }
    let silo_stock = radio_tower_rocket_cabinet("radio_silo_rocket_cabinet",
        [silo.x, silo.floor + 0.012, silo.z - silo.radius + 1.1], 0.0, EQUIPMENT_HIDE)
    let inside = subway_interior({
        layout = layout dark = subway_dark_surface() player = options.player control = control
        frame = frame
        socket = options.socket rank = options.rank bind_item = options["bind_item"]
        camera_rooms = ["lower", "lower", "upper", null]
        on_feed_use = fn(kind, index) { feed_use(kind, index) }
        // The indoor track stays under the line (in its frame) and always draws.
        lower = { zones = [
            ["radio_tower_lower_west_entrance", hall.max_x, fit.west_end, -0.3, layout.tunnel.height, -lower_z - 3.0, -lower_z + 3.0],
            ["radio_tower_lower_east_entrance", fit.east_end, hall.min_x, -0.3, layout.tunnel.height, -lower_z - 3.0, -lower_z + 3.0],
        ] }
        rooms = [{ id = "outside" zones = [] }]
        security = { camera_specs = cameras mitten_spawner = road != null on_local_shot = options["on_local_shot"]
            extra_targets = options["raider_targets"] on_turret_hit_ray = options["on_turret_hit_ray"]
            extra_monitor = true
            on_rocket_explosion = fn(point, turret) {
                if options["on_turret_rocket"] { options.on_turret_rocket(point, turret) }
            } }
        map = { name = "radio_tower_station_map" title = "Radio Tower Station" width = 6.4 height = 1.8 }
        silo = { sky = sky_glow floor_contents = silo_stock.root }
    })
    let rooms = inside.rooms
    on(rooms["pool"], "RoomLoaded", fn(event) { shell.set_pool_visible(!event.loaded) })
    inside.graph.set_current(rooms["outside"])

    // point: feet, in the frame's coordinates. margin widens the walls and
    // floors, not the roofs: feet within ROOF_STAND of a top are on it.
    fn in_volumes(point: vec3, volumes: any, margin: f32) -> bool {
        for bounds in volumes {
            if point[0] >= bounds.min[0] - margin && point[0] <= bounds.max[0] + margin
                && point[1] >= bounds.min[1] - 0.25 - margin && point[1] < bounds.max[1] - ROOF_STAND
                && point[2] >= bounds.min[2] - margin && point[2] <= bounds.max[2] + margin { return true }
        }
        return false
    }
    fn inside_shell(world_point: vec3) -> bool { return in_volumes(local_point(world_point), fit.volumes, 0.0) }
    // inside: in the building; shut_in: the outside unloaded (inside, except
    // at the silo's top, open to the sky).
    let gate = { inside = false shut_in = false shell_visible = true }
    // The roof camera's view of the outside (see ROOF_CAMERA): drawn while
    // shut in and wanted.
    let outside = { viewing = false capture_left = 0.0 drawn = false }
    fn apply_outside() {
        let drawn = gate.shut_in && (outside.viewing || outside.capture_left > 0.0)
        if drawn == outside.drawn { return }
        outside.drawn = drawn
        let shown = !gate.shut_in || drawn
        lower.root.query("#radio_tower_line_drawn").set_rendered(shown)
        if options["exterior_drawn"] { options.exterior_drawn(shown) }
    }
    fn feed_use(kind: str, index: f32) {
        if kind == "view" { outside.viewing = index == ROOF_CAMERA }
        if kind == "capture" && index == ROOF_CAMERA { outside.capture_left = ROOF_CAPTURE_SECONDS }
        // At once: a capture renders this frame.
        apply_outside()
    }
    fn near_silo_mouth(point: vec3) -> bool {
        let reach = silo_half + SILO_APPROACH
        return Math.abs(point[0] - silo.x) <= reach && Math.abs(point[2] - silo.z) <= reach
            && point[1] >= silo.top - SILO_APPROACH_BELOW && point[1] <= silo.top + SILO_APPROACH_ABOVE
    }
    let car_drawn = []
    for car in lower.train.cars() { car_drawn.push(true) }
    on_global("FrameTick", fn(event) {
        let at = options.player.root.world_trs().translation
        let point = local_point(at)
        let enclosed = in_volumes(point, fit.volumes, 0.0)
        gate.inside = enclosed
        update_films(point, enclosed)
        if options["morning"] {
            // Overlap the envelope past the walls and roof so a missed room
            // region at an edge doesn't flash the inward faces into view.
            let shell_visible = in_volumes(point, fit.entrances, 0.0) || !in_volumes(point, fit.volumes, 0.5)
            if shell_visible != gate.shell_visible {
                gate.shell_visible = shell_visible
                shell.root.set_rendered(shell_visible)
            }
        }
        let current = inside.graph.current()
        let shut_in = enclosed && current != rooms["silo_top"]
        if shut_in != gate.shut_in {
            gate.shut_in = shut_in
            lower.root.query("#radio_tower_line_drawn").set_rendered(!shut_in)
            upper.root.set_rendered(!shut_in)
            exit_cards.set_rendered(shut_in)
            if options["exterior_visible"] { options.exterior_visible(!shut_in) }
            // Shut in or out, the roof camera's view starts again from here.
            outside.drawn = false
        }
        if outside.capture_left > 0.0 { outside.capture_left = Math.max(0.0, outside.capture_left - event.dt_sec) }
        apply_outside()
        // In from outside: the room you're in (the camera's region picks it
        // too, but not if you were already inside a region when it went
        // outside). Out of the building: "outside", which unloads the inside,
        // or by the silo's mouth its top room.
        if enclosed {
            if current == rooms["outside"] {
                let room = inside.graph.locate(at)
                if room { inside.graph.set_current(room) }
            }
        } else {
            let wanted = rooms["outside"]
            if near_silo_mouth(point) { wanted = rooms["silo_top"] }
            if current != wanted { inside.graph.set_current(wanted) }
        }
        let cars = lower.train.cars()
        for i in range(len(cars)) {
            let car = cars[i]
            let draw = true
            if shut_in {
                let x = car.root.world_trs().translation[0]
                draw = x + car.length / 2.0 >= -fit.west_end && x - car.length / 2.0 <= -fit.east_end
            }
            if draw != car_drawn[i] { car_drawn[i] = draw car.root.set_rendered(draw) }
        }
        lower.train.tick(event.dt_sec)
        control.tick(event.dt_sec)
    })
    return {
        contains = inside_shell
        train = lower.train layout = layout control = control road = road
        march_frame = { local_point = local_point world_point = world_point approach = [] }
        consoles = fn() { return inside.security.room.console_approaches }
        headset = inside.security.room.headset
        // A node drawn with the security room, in the station frame's coordinates.
        security_room_extras = inside.security.room_extras
        silo_rocket_supply = { root = silo_stock.stock label = silo_stock.label
            approach = world_point(silo_stock.approach) local_reach = 3.0 }
        indoors = fn() { return gate.inside }
        // The outside is being drawn for the roof camera while you're shut in.
        outside_view = fn() { return outside.drawn }
        // The room graph's current room's name ("outside" out of the building).
        room = fn() { return inside.name_of(inside.graph.current()) }
        // Over either open line: leg rockets cool there, even under thrust.
        rail_recharge = fn(point) {
            return lower.in_recharge(point) || upper.in_recharge(point) || (west != null && west.in_recharge(point))
        }
        connect = fn(group, address) {
            lower.train.connect(group, address)
            control.connect(group, address)
            for link in inside.links { link.connect(group, address) }
            if side_street { side_street.connect(group, address) }
        }
        disconnect = fn() {
            lower.train.disconnect()
            control.disconnect()
            for link in inside.links { link.disconnect() }
            if side_street { side_street.disconnect() }
        }
    }
}

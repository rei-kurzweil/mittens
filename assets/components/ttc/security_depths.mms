import { matcap_metal } from "../materials/matcap_metal.mms"
import { kawaii_stars_glow } from "../backgrounds/kawaii_stars_glow.mms"
import { framed_blast_door } from "../blast_door_frame.mms"
import { subway_loop_boiler_room } from "../towns/subway_loop_boiler_room.mms"
import { subway_loop_silo, subway_silo_plan } from "../towns/subway_loop_silo.mms"
import { hall_concrete, HALL_CONCRETE } from "./hall_parts.mms"

// What's off Line 1's security corridor and room, as in the Subway Station:
// the boiler room and the missile silo (its hall behind a blast door in the
// security room's right-hand wall), without the crawl-through vents. The
// silo's mouth is closed by a grille: it looks out on a night sky, whose
// glowing stars show once you're in its top room, and nobody gets out.
//
// In the layout's frame. options: name, layout (subway_loop_layout's, its
// silo.vent_z null), graph (the RoomGraph: links its own rooms), corridor
// (the corridor's Room), sky ([r, g, b], the mouth's glow from below).
// The boiler room and silo draw only where they can be seen from: call
// set_silo_open when the silo's door opens or shuts.
// Returns { root, silo_hall (its Room), side_door (control_room's
// right_door), door (the silo's blast_door, open), door_root (link it
// between the security room and silo_hall), buttons ({ outside (the
// security room's side), inside }: { at, yaw }), set_silo_open(on) }.
type SecurityDepthsOptions = { name: str, layout: any, graph: any, corridor: any, sky: vec3 }
let CHROME = "assets/textures/pool/chrome-matcap.png"
// The grille: this far under the mouth, bars this far apart.
let GRILLE_DROP = 0.45
let BAR_SPACING = 1.0
let STAR_RADIUS = 60.0

// A floor to stand on (drawn by the room it's under): x0, x1, z0, z1, its top.
fn floor_solid(x0: f32, x1: f32, z0: f32, z1: f32, top: f32) -> any {
    return T.position((x0 + x1) / 2.0, top - 0.25, (z0 + z1) / 2.0).scale(x1 - x0, 0.5, z1 - z0) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

fn silo_grille(name: str, silo: any) -> any {
    let r = silo.radius
    let bars = []
    let count = Math.floor(r / BAR_SPACING)
    for i in range(2 * count + 1) {
        let at = (i - count) * BAR_SPACING
        bars.push({ at = [at, 0.0] size = [0.05, 0.05, 2.0 * Math.sqrt(r * r - at * at)] })
    }
    for at in [-r / 2.0, r / 2.0] {
        bars.push({ at = [0.0, at] size = [2.0 * Math.sqrt(r * r - at * at), 0.12, 0.12] })
    }
    return T.position(silo.x, silo.top - GRILLE_DROP, silo.z) {
        name = name
        CombineMesh {
            matcap_metal()
            Texture.with_uri(CHROME)
            TextureFiltering.linear()
            for bar in bars {
                T.position(bar.at[0], 0.0, bar.at[1]).scale(bar.size[0], bar.size[1], bar.size[2]) { R.cube() {} }
            }
        }
        T.scale(2.0 * r, 0.3, 2.0 * r) { Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() {} } }
    }
}

export fn security_depths(options: SecurityDepthsOptions) -> any {
    let name = options.name
    let layout = options.layout
    let graph = options.graph
    let boiler = subway_loop_boiler_room(layout, null)
    let plan = subway_silo_plan(layout)
    let silo = subway_loop_silo(plan, { sky = options.sky })
    let shaft = layout.silo
    let boiler_room = layout.boiler.room
    let hall = plan.hall

    let framed = framed_blast_door({ name = name + "_silo_door" width = plan.door_spec.width height = plan.door_spec.height
        side = plan.door_spec.side surface = hall_concrete() color = HALL_CONCRETE })
    let at = plan.door_spec.position
    let door_root = T.position(at[0], at[1], at[2]).rotation(0.0, plan.door_spec.yaw, 0.0) { framed.root }

    let grille = silo_grille(name + "_silo_grille", shaft)
    silo.view.attach(grille)
    // Fixed stars: twinkling would tick every frame.
    let stars = kawaii_stars_glow({ count = 220 radius = STAR_RADIUS center = [shaft.x, shaft.top, shaft.z]
        size = [0.3, 1.0] lowest = 0.1 twinkle = 0.0 })
    silo.rooms.silo_top.attach(stars.root)

    let root = T {
        name = name
        boiler.root
        silo.root
        door_root
        floor_solid(boiler_room.min_x, boiler_room.max_x, boiler_room.min_z, boiler_room.max_z, boiler_room.floor)
        floor_solid(shaft.x - shaft.radius, shaft.x + shaft.radius, shaft.z - shaft.radius, shaft.z + shaft.radius, shaft.floor)
        floor_solid(hall.start_x - 0.6, hall.end_x + 0.3, hall.z0 - 0.3, hall.z1, 0.0)
    }

    for pair in boiler.links { graph.link(pair[0], pair[1]) }
    for pair in silo.links { graph.link(pair[0], pair[1]) }
    graph.link(options.corridor, boiler.rooms.boiler_hall)
    // The silo is in sight from the corridor with both doors open.
    graph.link(options.corridor, silo.rooms.silo_hall)

    // The boiler room is round its hall's corner from the corridor, the
    // silo behind its door: neither draws until it could be seen.
    let state = { room = null silo_open = true }
    fn show() {
        let in_silo = false
        for id in ["silo_hall", "silo", "silo_top"] { if state.room == silo.rooms[id] { in_silo = true } }
        let at_top = state.room == silo.rooms.silo_top
        silo.view.set_rendered(in_silo || state.silo_open)
        silo.set_sky_glow(!at_top)
        stars.root.set_rendered(at_top)
        boiler.view.set_rendered(state.room == boiler.rooms.boiler_hall || state.room == boiler.rooms.boiler)
    }
    show()
    on(graph, "RoomChanged", fn(event) {
        state.room = event.to
        state.silo_open = framed.door.shut_now() == false
        show()
    })
    // Opening draws it at once; shut, it goes on drawing until you change
    // rooms, so it doesn't vanish behind the closing door.
    fn set_silo_open(on: bool) {
        if !on || state.silo_open { return }
        state.silo_open = true
        show()
    }
    let beside = at[0] - plan.door_spec.width / 2.0 - 0.4
    return {
        root = root silo_hall = silo.rooms.silo_hall side_door = plan.room_door door = framed.door door_root = door_root
        buttons = {
            outside = { at = [beside, 1.2, hall.wall_inner + 0.03] yaw = 0.0 }
            inside = { at = [beside, 1.2, hall.z1 - 0.03] yaw = Math.pi }
        }
        set_silo_open = set_silo_open
    }
}

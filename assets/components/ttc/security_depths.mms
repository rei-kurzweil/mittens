import { matcap_metal } from "../materials/matcap_metal.mms"
import { kawaii_stars_glow } from "../backgrounds/kawaii_stars_glow.mms"
import { framed_blast_door } from "../blast_door_frame.mms"
import { subway_loop_boiler_room } from "../towns/subway_loop_boiler_room.mms"
import { subway_loop_silo, subway_silo_plan } from "../towns/subway_loop_silo.mms"
import { subway_silo_vent } from "../towns/subway_silo_vent.mms"
import { security_vent } from "./security_vent.mms"
import { hall_concrete, HALL_CONCRETE } from "./hall_parts.mms"

// What's off Line 1's security corridor and room, as in the Subway Station:
// the boiler room, the missile silo (its hall behind a blast door in the
// security room's right-hand wall) and the crawl-through vents, from the
// security room to the boiler room and on from there to the silo. The silo's
// mouth is closed by a grille: it looks out on a night sky, dark but for its
// glowing stars, and nobody gets out.
//
// In the layout's frame. options: name, layout (line_security_layout()),
// graph (the RoomGraph: links its own rooms), corridor (the corridor's Room).
// The boiler room and silo draw only where they can be seen from: call
// set_silo_open when the silo's door opens or shuts.
// Returns { root, side_door, left_vent (control_room's right_door and
// left_vent), door (the silo's blast_door, open), button ({ at, yaw }: the
// silo door's, on the security room's side; there's none in the silo),
// set_silo_open(on), grates ([{ target, a, b }]: the vents' grates and the
// two rooms each is between (a null: the security room), for
// link_security), link_security(room, grate_roots) (once the security room is
// a Room: links it, and hangs each grate, shared by the scene or not, between
// its rooms) }.
type SecurityDepthsOptions = { name: str, layout: any, graph: any, corridor: any }
let CHROME = "assets/textures/pool/chrome-matcap.png"
// The grille: this far under the mouth, bars this far apart.
let GRILLE_DROP = 0.45
let BAR_SPACING = 1.0
let STAR_RADIUS = 60.0
let STARS = 360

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
    let plan = subway_silo_plan(layout)
    let vent = security_vent(name + "_vent", layout)
    let silo_vent = subway_silo_vent(plan.vent, false)
    let boiler = subway_loop_boiler_room(layout, { west_vents = [vent.boiler_opening, plan.vent.boiler_west_opening] })
    let silo = subway_loop_silo(plan, {})
    // No glow in the mouth: it's night out there.
    silo.set_sky_glow(false)
    let shaft = layout.silo
    let boiler_room = layout.boiler.room
    let hall = plan.hall

    let framed = framed_blast_door({ name = name + "_silo_door" width = plan.door_spec.width height = plan.door_spec.height
        side = plan.door_spec.side surface = hall_concrete() color = HALL_CONCRETE })
    let at = plan.door_spec.position
    let door_root = T.position(at[0], at[1], at[2]).rotation(0.0, plan.door_spec.yaw, 0.0) { framed.root }

    let grille = silo_grille(name + "_silo_grille", shaft)
    silo.view.attach(grille)
    // Fixed stars: twinkling would tick every frame. Enough of them that a
    // couple of dozen show from the silo's floor.
    let stars = kawaii_stars_glow({ count = STARS radius = STAR_RADIUS center = [shaft.x, shaft.top, shaft.z]
        size = [0.3, 1.0] lowest = 0.1 twinkle = 0.0 })
    silo.view.attach(stars.root)

    let root = T {
        name = name
        boiler.root
        silo.root
        vent.root
        silo_vent.root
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
    // The stars show from anywhere in the silo, down to its floor.
    let state = { room = null silo_open = true }
    let from_silo = [silo.rooms.silo_hall, silo.rooms.silo, silo.rooms.silo_top, silo_vent.room]
    let from_boiler = [boiler.rooms.boiler_hall, boiler.rooms.boiler, vent.room, silo_vent.room]
    fn in_one_of(rooms: any) -> bool {
        for room in rooms { if state.room == room { return true } }
        return false
    }
    fn show() {
        let in_silo = in_one_of(from_silo)
        silo.view.set_rendered(in_silo || state.silo_open)
        stars.root.set_rendered(in_silo)
        boiler.view.set_rendered(in_one_of(from_boiler))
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
    let grates = [
        { target = vent.grates[0] a = null b = vent.room },
        { target = vent.grates[1] a = vent.room b = boiler.rooms.boiler },
        { target = silo_vent.grates[0] a = silo.rooms.silo b = silo_vent.room },
        { target = silo_vent.grates[1] a = silo_vent.room b = boiler.rooms.boiler }
    ]
    fn link_security(room: any, grate_roots: any) {
        graph.link(room, silo.rooms.silo_hall, door_root)
        for i in range(len(grates)) {
            let a = grates[i].a
            if a == null { a = room }
            root.attach(grate_roots[i])
            graph.link(a, grates[i].b, grate_roots[i])
        }
    }
    return {
        root = root side_door = plan.room_door left_vent = vent.room_opening door = framed.door
        button = { at = [beside, 1.2, hall.wall_inner + 0.03] yaw = 0.0 }
        set_silo_open = set_silo_open grates = grates link_security = link_security
    }
}

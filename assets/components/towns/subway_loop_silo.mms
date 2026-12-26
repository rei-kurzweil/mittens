import { anime_surface } from "../materials/anime_surface.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { matcap_metal } from "../materials/matcap_metal.mms"
import { gaussian_glow_material, glow_point } from "../materials/glow_splat.mms"
import { room_box } from "../room_graph.mms"
import { subway_silo_vent_plan } from "./subway_silo_vent.mms"

// The rocket silo behind the security room (subway_loop_layout's silo): a
// tall concrete cylinder, seen from inside, floor on the ground under the
// mountain and an octagonal mouth open to the sky at its top. Partial ring
// floors run round the wall at each of silo.rings' heights, each turned a
// third further round than the one below, with chrome railings along both
// edges and a two-rail ladder up from the level below (all Climbable:
// grip a rail to pull yourself along).
//
// Two ways in, both at the bottom: a separate vent from the boiler room (its
// opening low in the wall), and a hall from the security room's right-hand
// wall (a blast door, locked until it's opened from the wall map; the
// security wing builds the door from door_spec) running along the outside
// of that wall into the silo.
//
// Rooms: "silo_hall", "silo" (the shaft up to TOP_ROOM below the top) and
// "silo_top" (the top of it: the scene loads the outside there). Until
// you reach the top the mouth shows a glow of the sky (set_sky_glow).
//
// subway_silo_plan(layout) is the shared geometry: { silo, vent (the
// duct plan, or null with no layout.silo.vent_z: then no vent or opening), room_door (control_room's right_door), door_spec
// (a blast door spec for the security wing), volumes ([[x0, x1, y0, y1,
// z0, z1]] for a building shell), mouth ([x0, x1, z0, z1] and y: the
// shell's opening) }.
// subway_loop_silo(layout, options): options.sky (the glow's colour,
// [r, g, b]). Returns { root (collision, zones and the mouth's collar:
// always there), view (the room's drawing), rooms ({ silo_hall, silo,
// silo_top }: native Rooms), links ([[room, room]]), joins ([{ to, room }]:
// links to the scene's rooms by name, "security_room"),
// set_sky_glow(on) }.
let WALL = 0.3
let HALL_WIDTH = 1.3
let HALL_HEIGHT = 2.7
// The door into the hall: its centre along the security room's right-hand
// wall (control_room's local z), its opening.
let DOOR_LOCAL_Z = -2.0
let DOOR_WIDTH = 1.1
let DOOR_HEIGHT = 2.3
// Ring floors: how far in from the wall, how much of the way round, and
// their slab's thickness.
let RING_DEPTH = 1.8
let RING_SWEEP = 4.71238898
let RING_SLAB = 0.15
let RAIL_HEIGHT = 1.0
let POST_SPACING = 1.5
// How far a ladder stands off its ring's open end (metres, round the shaft).
let LADDER_GAP = 0.25
// The top part ("silo_top") starts this far below the mouth.
let TOP_ROOM = 5.5
let SEGMENTS = 40
let CONCRETE = [0.66, 0.67, 0.68]
let GRATING = [0.30, 0.32, 0.35]
let CHROME = "assets/textures/pool/chrome-matcap.png"

fn box_span(x0, x1, y0, y1, z0, z1) {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}
fn cube(part, color) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}
// A box turned to angle theta round the silo's axis (theta from +X toward
// +Z): its X along the wall (tangent), its Z out from the axis. kind:
// "panel" (a cube, coloured by its CombineMesh), "solid" or "rail" (a
// collider). Built here: a component written inline as an argument stays
// unbuilt.
fn around(silo, theta, radius, y, size, kind) {
    let x = silo.x + radius * Math.cos(theta)
    let z = silo.z + radius * Math.sin(theta)
    let friction = 0.85
    if kind == "rail" { friction = 0.5 }
    if kind == "panel" {
        return T.position(x, y, z).rotation(0.0, -theta - Math.pi / 2.0, 0.0) {
            T.scale(size[0], size[1], size[2]) { R.cube() { C.rgba(CONCRETE[0], CONCRETE[1], CONCRETE[2], 1.0) } }
        }
    }
    return T.position(x, y, z).rotation(0.0, -theta - Math.pi / 2.0, 0.0) {
        T.scale(size[0], size[1], size[2]) { Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(friction) {} } }
    }
}

export fn subway_silo_plan(layout) {
    let silo = layout.silo
    let room = layout.security.room
    let r = silo.radius
    // Where a line at z meets the wall's inner face on the security room's
    // side (+X), and that point's angle round the axis.
    fn east_x(z) {
        let dz = z - silo.z
        return silo.x + Math.sqrt(Math.max(0.0, r * r - dz * dz))
    }
    fn east_angle(z) {
        let dz = z - silo.z
        return Math.atan2(dz, Math.sqrt(Math.max(0.0, r * r - dz * dz)))
    }
    let vent = null
    let vent_volumes = []
    let vent_face = null
    if silo["vent_z"] != null {
        vent = subway_silo_vent_plan(layout)
        vent_volumes = vent.volumes
        vent_face = vent.silo_face
    }
    // The security room is turned a quarter round (its local x is world
    // -z, local z world x), centred at room.x, room.z: its right-hand wall
    // is its -z side.
    let wall_inner = room.z - room.width / 2.0
    let wall_outer = wall_inner - WALL
    let door_x = room.x + DOOR_LOCAL_Z
    let back_x = room.x - room.depth / 2.0 - WALL
    let hall = { z0 = wall_outer - HALL_WIDTH z1 = wall_outer wall_inner = wall_inner back_x = back_x
        // East past the door's pocket (blast_door slides +x into the wall).
        end_x = door_x + 2.3 start_x = east_x(wall_outer - HALL_WIDTH) }
    // The hall's gap in the round wall; the vent comes in through a flat
    // face of its own (vent.silo_face).
    let gaps = [
        { a0 = east_angle(hall.z0 - WALL) a1 = east_angle(wall_inner) top = HALL_HEIGHT },
    ]
    let outer = r + WALL + 0.12
    let volumes = [
        [silo.x - outer, silo.x + outer, silo.floor, silo.top, silo.z - outer, silo.z + outer],
        [hall.start_x - 0.6, hall.end_x + WALL + 0.12, 0.0, HALL_HEIGHT + WALL + 0.12, hall.z0 - WALL - 0.12, wall_inner + 0.12],
    ]
    for volume in vent_volumes { volumes.push(volume) }
    return {
        silo = silo vent = vent hall = hall gaps = gaps volumes = volumes face = vent_face
        mouth = { rect = [silo.x - outer, silo.x + outer, silo.z - outer, silo.z + outer] y = silo.top half = outer }
        room_door = { z = DOOR_LOCAL_Z width = DOOR_WIDTH height = DOOR_HEIGHT }
        door_spec = { label = "Silo" rooms = ["security_room", "silo_hall"] position = [door_x, DOOR_HEIGHT / 2.0, wall_inner - WALL / 2.0]
            yaw = 0.0 width = DOOR_WIDTH height = DOOR_HEIGHT side = 1.0 }
    }
}

export fn subway_loop_silo(plan, options) {
    let silo = plan.silo
    let r = silo.radius
    let concrete = ground_surface("concrete", "middle")
    let grating = anime_surface()
    let chrome = matcap_metal()
    let sky = [0.80, 0.88, 1.0]
    if options && options["sky"] { sky = options.sky }

    // The lower wall: flat panels round the bottom (up to the hall's
    // height), left out where the vent and the hall come in (only up to
    // each gap's top); above them one lathe from there to the mouth.
    let step = 2.0 * Math.pi / SEGMENTS
    let chord = 2.0 * (r + WALL) * Math.tan(step / 2.0) + 0.04
    let face = plan.face
    let low = []
    for i in range(SEGMENTS) {
        let a0 = i * step - Math.pi
        let a1 = a0 + step
        // The vent's flat face replaces the panels it spans.
        if face {
            let off = (a0 + a1) / 2.0 - face.theta
            if Math.abs(Math.atan2(Math.sin(off), Math.cos(off))) < face.half_angle { continue }
        }
        let bottom = 0.0
        for gap in plan.gaps {
            if a1 > gap.a0 && a0 < gap.a1 { bottom = Math.max(bottom, gap.top) }
        }
        if bottom < HALL_HEIGHT { low.push({ theta = (a0 + a1) / 2.0 bottom = bottom }) }
    }
    // The flat face: a chord of the inner circle, with the vent's opening
    // in its middle (left and right of it full height, a lintel over it),
    // and a cap over the sliver between its top and the round wall above.
    let face_n = [1.0, 0.0]
    let face_half = 0.0
    if face {
        face_n = [Math.cos(face.theta), Math.sin(face.theta)]
        face_half = r * Math.sin(face.half_angle) + 0.02
    }
    let face_t = [-face_n[1], face_n[0]]
    fn face_piece(u0, u1, y0, y1, radius, depth, kind) {
        let u = (u0 + u1) / 2.0
        let x = silo.x + face_n[0] * radius + face_t[0] * u
        let z = silo.z + face_n[1] * radius + face_t[1] * u
        let size = [u1 - u0, y1 - y0, depth]
        let turn = -face.theta - Math.pi / 2.0
        if kind == "panel" {
            return T.position(x, (y0 + y1) / 2.0, z).rotation(0.0, turn, 0.0) {
                T.scale(size[0], size[1], size[2]) { R.cube() { C.rgba(CONCRETE[0], CONCRETE[1], CONCRETE[2], 1.0) } }
            }
        }
        return T.position(x, (y0 + y1) / 2.0, z).rotation(0.0, turn, 0.0) {
            T.scale(size[0], size[1], size[2]) { Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} } }
        }
    }
    fn face_pieces(kind) {
        if !face { return [] }
        let w = face.width / 2.0
        let mid = face.apothem + WALL / 2.0
        let cap_depth = r + WALL - face.apothem
        return [
            face_piece(-face_half, -w, 0.0, HALL_HEIGHT, mid, WALL, kind),
            face_piece(w, face_half, 0.0, HALL_HEIGHT, mid, WALL, kind),
            face_piece(-w, w, face.top, HALL_HEIGHT, mid, WALL, kind),
            face_piece(-face_half, face_half, HALL_HEIGHT, HALL_HEIGHT + 0.05, face.apothem + cap_depth / 2.0, cap_depth, kind),
        ]
    }
    fn panel(theta, y0, y1) { return around(silo, theta, r + WALL / 2.0, (y0 + y1) / 2.0, [chord, y1 - y0, WALL], "panel") }
    fn panel_solid(theta, y0, y1) { return around(silo, theta, r + WALL / 2.0, (y0 + y1) / 2.0, [chord, y1 - y0, WALL], "solid") }

    // The hall: along the outside of the security room's right-hand wall,
    // from the door's pocket west into the silo. Its north side is that
    // wall, then (past the room's back corner) a wall of its own.
    let hall = plan.hall
    let hall_walls = [
        box_span(hall.start_x - 0.4, hall.back_x, 0.0, HALL_HEIGHT, hall.z1, hall.wall_inner),
        box_span(hall.start_x - 0.6, hall.end_x + WALL, 0.0, HALL_HEIGHT, hall.z0 - WALL, hall.z0),
        box_span(hall.end_x, hall.end_x + WALL, 0.0, HALL_HEIGHT, hall.z0, hall.z1),
        box_span(hall.start_x - 0.6, hall.end_x + WALL, HALL_HEIGHT, HALL_HEIGHT + WALL, hall.z0 - WALL, hall.wall_inner),
    ]
    // Ring floors, railings and ladders. Each ring covers RING_SWEEP of the
    // way round from its start (theta, from +X toward +Z).
    let inner_r = r - RING_DEPTH
    let rings = []
    for k in range(len(silo.rings)) {
        rings.push({ y = silo.rings[k] start = 0.6 + k * 2.0 * Math.pi / 3.0 below = silo.floor })
        if k > 0 { rings[k].below = silo.rings[k - 1] }
    }
    fn ring_view(ring, k) {
        // The annuli lie in XY: turned flat (-pi/2 about X) one runs from
        // +X toward -Z, so its angles are theta's negated.
        let key_top = "subway/silo/ring_top/" + k + "/v1"
        return T {
            name = "subway_silo_ring_" + k
            T.position(silo.x, ring.y, silo.z).rotation(-Math.pi / 2.0, 0.0, 0.0) {
                R.partial_annulus_2d(inner_r, r, -ring.start - RING_SWEEP, RING_SWEEP, 48) { grating C.rgba(GRATING[0], GRATING[1], GRATING[2], 1.0) }
            }
            T.position(silo.x, ring.y - RING_SLAB, silo.z).rotation(Math.pi / 2.0, 0.0, 0.0) {
                R.partial_annulus_2d(inner_r, r, ring.start, RING_SWEEP, 48) { grating C.rgba(GRATING[0] * 0.7, GRATING[1] * 0.7, GRATING[2] * 0.7, 1.0) }
            }
            // Railings along the inner edge (top and middle) and a handrail
            // along the wall: chrome, Climbable.
            for rail in [[inner_r + 0.05, RAIL_HEIGHT], [inner_r + 0.05, RAIL_HEIGHT * 0.5], [r - 0.12, 0.9]] {
                T.position(silo.x, ring.y + rail[1], silo.z) {
                    Climbable {}
                    R.partial_torus(rail[0], 0.025, ring.start, RING_SWEEP, 64, 12) {
                        chrome Texture.with_uri(CHROME) TextureFiltering.linear() Raycastable.enabled()
                    }
                }
            }
        }
    }
    // The ring's slab and its railing's wall as boxes round the arc.
    fn ring_solids(ring) {
        let count = Math.ceil(RING_SWEEP * r / 1.0)
        let da = RING_SWEEP / count
        let parts = []
        for i in range(count) {
            let theta = ring.start + (i + 0.5) * da
            let mid = (inner_r + r) / 2.0
            parts.push(around(silo, theta, mid, ring.y - RING_SLAB / 2.0, [2.0 * r * Math.tan(da / 2.0) + 0.05, RING_SLAB, RING_DEPTH], "solid"))
            parts.push(around(silo, theta, inner_r + 0.05, ring.y + RAIL_HEIGHT / 2.0, [2.0 * inner_r * Math.tan(da / 2.0) + 0.05, RAIL_HEIGHT, 0.06], "rail"))
        }
        return parts
    }
    // Posts under the inner rail (drawn together), and a ladder up to the
    // ring from the level below, by the wall a little way into the ring.
    fn ring_posts(ring) {
        let count = Math.max(2, Math.ceil(RING_SWEEP * inner_r / POST_SPACING) + 1)
        let posts = []
        for i in range(count) {
            let theta = ring.start + RING_SWEEP * i / (count - 1)
            posts.push([silo.x + (inner_r + 0.05) * Math.cos(theta), ring.y, silo.z + (inner_r + 0.05) * Math.sin(theta)])
        }
        return posts
    }
    // A ladder up to the ring from the level below, standing just off the
    // ring's starting edge (its open end), rails across the ring's depth:
    // climb it facing the ring and step forward onto it at the top. Every
    // level below spans that angle (each ring is turned a third further),
    // so its foot stands on one; the rails reach RAIL_HEIGHT over the ring.
    fn ladder(ring) {
        let mid = (inner_r + r) / 2.0
        let theta = ring.start - LADDER_GAP / mid
        let height = ring.y + RAIL_HEIGHT - ring.below
        let rungs = Math.floor((ring.y - ring.below) / 0.3)
        let content = T {
            for side in [-1.0, 1.0] {
                T.position(side * 0.22, height / 2.0, 0.0) {
                    Climbable {}
                    T.position(0.0, -height / 2.0, 0.0) {
                        R.cylinder(0.025, height, 16) { chrome Texture.with_uri(CHROME) TextureFiltering.linear() Raycastable.enabled() }
                    }
                    Zone.capsule_y(0.025, height / 2.0 - 0.025) { Collidable.static().friction(0.5) {} }
                }
            }
            CombineMesh {
                chrome
                Texture.with_uri(CHROME)
                TextureFiltering.linear()
                for i in range(rungs) {
                    T.position(-0.22, 0.3 * (i + 1), 0.0).rotation(0.0, 0.0, -Math.pi / 2.0) { R.cylinder(0.02, 0.44, 12) {} }
                }
            }
        }
        // Local X out from the axis (the rails either side across the
        // ring's depth), local +Z round toward the ring.
        return T.position(silo.x + mid * Math.cos(theta), ring.below, silo.z + mid * Math.sin(theta))
            .rotation(0.0, -theta, 0.0) { content }
    }

    // The mouth: a collar over the top, a square (the shell's opening) with
    // an octagon cut from it, as eight flat pieces facing up and eight down.
    // The octagon sits inside the wall, so the collar covers its top edge.
    let half = plan.mouth.half
    let apothem = r - 0.3
    let corner = apothem / Math.cos(Math.pi / 8.0)
    fn on_square(p) {
        let m = Math.max(Math.abs(p[0]), Math.abs(p[1]))
        return [p[0] * half / m, p[1] * half / m]
    }
    let collar_pieces = []
    for k in range(8) {
        let a0 = Math.pi / 8.0 + k * Math.pi / 4.0
        let a1 = a0 + Math.pi / 4.0
        let v0 = [corner * Math.cos(a0), corner * Math.sin(a0)]
        let v1 = [corner * Math.cos(a1), corner * Math.sin(a1)]
        let p0 = on_square(v0)
        let p1 = on_square(v1)
        let points = [v0, v1, p1]
        // An edge facing a corner of the square takes that corner in.
        if (Math.abs(p0[0]) > Math.abs(p0[1])) != (Math.abs(p1[0]) > Math.abs(p1[1])) {
            let mid = (a0 + a1) / 2.0
            let sx = half
            let sz = half
            if Math.cos(mid) < 0.0 { sx = -half }
            if Math.sin(mid) < 0.0 { sz = -half }
            points.push([sx, sz])
        }
        points.push(p0)
        collar_pieces.push(points)
    }
    // Points are [x, z] about the axis; laid flat facing up, the polygon's
    // y is -z; facing down, z.
    fn collar(face_up) {
        let out = []
        for k in range(8) {
            let pts = []
            for p in collar_pieces[k] {
                if face_up { pts.push([p[0], -p[1]]) } else { pts.push([p[0], p[1]]) }
            }
            let key = "subway/silo/collar_" + k + "_down/v1"
            let angle = Math.pi / 2.0
            if face_up {
                key = "subway/silo/collar_" + k + "_up/v1"
                angle = -Math.pi / 2.0
            }
            // Bind with let: a component written inline as an argument stays unbuilt.
            let piece = T.rotation(angle, 0.0, 0.0) { R.polygon(key, pts) {} }
            out.push(piece)
        }
        return out
    }
    let collar_up = collar(true)
    let collar_down = collar(false)
    let collar_solids = []
    for side in [-1.0, 1.0] {
        collar_solids.push(box_span(silo.x + side * apothem, silo.x + side * half, silo.top - 0.3, silo.top, silo.z - half, silo.z + half))
        collar_solids.push(box_span(silo.x - half, silo.x + half, silo.top - 0.3, silo.top, silo.z + side * apothem, silo.z + side * half))
    }
    let mouth = T.position(silo.x, silo.top + 0.005, silo.z) {
        name = "subway_silo_mouth"
        CombineMesh {
            name = "subway_silo_collar"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            C.rgba(CONCRETE[0], CONCRETE[1], CONCRETE[2], 1.0)
            for piece in collar_up { piece }
            T.position(0.0, -0.3, 0.0) { for piece in collar_down { piece } }
        }
        // The corners between the octagon's slanted sides and the square.
        for k in range(4) {
            let mid = Math.pi / 4.0 + k * Math.pi / 2.0
            let d = (apothem + half * 1.41421356) / 2.0
            T.position(d * Math.cos(mid), -0.15, d * Math.sin(mid)).rotation(0.0, -mid, 0.0).scale(half * 1.41421356 - apothem, 0.3, 2.0 * (half - apothem) + 1.0) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
            }
        }
    }

    // The sky glowing in the mouth, while the outside isn't loaded: one big
    // splat filling the octagon, a little under its top.
    let glow = T.position(silo.x, silo.top - 0.6, silo.z) {
        name = "subway_silo_sky_glow"
        Raycastable.disabled()
        gaussian_glow_material(1.4)
        glow_point(apothem * 0.95, [sky[0], sky[1], sky[2], 0.6])
    }

    let view = T {
        name = "subway_silo_view"
        if options && options["floor_contents"] { options.floor_contents }
        CombineMesh {
            name = "subway_silo_concrete"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for seg in low { panel(seg.theta, seg.bottom, HALL_HEIGHT) }
            for piece in face_pieces("panel") { piece }
            for part in hall_walls { cube(part, CONCRETE) }
            // The floor, 1 cm over the ground the silo stands on.
            T.position(silo.x, silo.floor, silo.z) { R.cylinder(r, 0.01, 48) { C.rgba(CONCRETE[0] * 0.8, CONCRETE[1] * 0.8, CONCRETE[2] * 0.8, 1.0) } }
            T.position((hall.start_x + hall.end_x) / 2.0, 0.005, (hall.z0 + hall.z1) / 2.0).scale(hall.end_x - hall.start_x + 0.6, 0.01, HALL_WIDTH) {
                R.cube() { C.rgba(CONCRETE[0] * 0.8, CONCRETE[1] * 0.8, CONCRETE[2] * 0.8, 1.0) }
            }
        }
        // The wall above the panels, facing in (a profile walked down
        // faces the axis).
        T.position(silo.x, 0.0, silo.z) {
            R.lathe([[r, silo.top], [r, HALL_HEIGHT]], 64) { concrete.material Texture.with_uri(concrete.uri) TextureFiltering.linear()
                C.rgba(CONCRETE[0], CONCRETE[1], CONCRETE[2], 1.0) }
        }
        for k in range(len(rings)) { ring_view(rings[k], k) }
        CombineMesh {
            name = "subway_silo_posts"
            chrome
            Texture.with_uri(CHROME)
            TextureFiltering.linear()
            for ring in rings {
                for post in ring_posts(ring) {
                    T.position(post[0], post[1], post[2]) { R.cylinder(0.025, RAIL_HEIGHT, 12) {} }
                }
            }
        }
        for ring in rings { ladder(ring) }
        // Lights up the shaft, and one in the hall.
        for y in [2.5, 8.0, 13.5] {
            T.position(silo.x, y, silo.z) { PL.color(1.0, 0.86, 0.66).intensity(1.2).distance(12.0) }
        }
        T.position((hall.start_x + hall.end_x) / 2.0, HALL_HEIGHT - 0.2, (hall.z0 + hall.z1) / 2.0) {
            PL.color(0.85, 0.90, 1.0).intensity(0.6).distance(6.0)
        }
        glow
    }

    // Rooms: the hall, the shaft, and its top (where the outside loads).
    let zones = T { name = "subway_silo_zones" }
    fn zone(name, x0, x1, y0, y1, z0, z1) {
        let one = room_box(name, x0, x1, y0, y1, z0, z1)
        zones.attach(one.spot)
        return one.zone
    }
    let split = silo.top - TOP_ROOM
    let hall_room = Room.region(
        zone("subway_silo_hall_zone", hall.start_x, hall.end_x, -1.0, HALL_HEIGHT, hall.z0, hall.z1)
    ).label("Silo hall") { name = "silo_hall" }
    let silo_room = Room.region(
        zone("subway_silo_zone", silo.x - r, silo.x + r, -1.0, split, silo.z - r, silo.z + r)
    ).label("Silo") {
        name = "silo"
        view
    }
    let top_room = Room.region(
        zone("subway_silo_top_zone", silo.x - r, silo.x + r, split, silo.top + 1.0, silo.z - r, silo.z + r)
    ).with(silo_room).label("Silo top") { name = "silo_top" }
    let rooms = { silo_hall = hall_room silo = silo_room silo_top = top_room }
    // The hall draws with the silo's view, so it's in it; it loads from
    // either side. joins: links to the scene's rooms, by name.
    let links = [[hall_room, silo_room], [silo_room, top_room]]
    let joins = [{ to = "security_room" room = hall_room }]

    let root = T {
        name = "subway_silo"
        hall_room
        silo_room
        top_room
        zones
        mouth
        for seg in low { panel_solid(seg.theta, seg.bottom, HALL_HEIGHT) }
        for piece in face_pieces("solid") { piece }
        for i in range(SEGMENTS) { panel_solid(i * step - Math.pi + step / 2.0, HALL_HEIGHT, silo.top) }
        for part in hall_walls { solid(part) }
        for ring in rings { for part in ring_solids(ring) { part } }
    }
    for part in collar_solids { root.attach(solid(part)) }
    fn set_sky_glow(on) { glow.set_rendered(on) }
    return { root = root view = view rooms = rooms links = links joins = joins set_sky_glow = set_sky_glow plan = plan }
}

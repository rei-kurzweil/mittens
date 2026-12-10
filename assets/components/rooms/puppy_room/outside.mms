import { kawaii_twilight_sky_with_material } from "../../backgrounds/kawaii-twilight-sky.mms"
import { kawaii_twilight_sky_material } from "../../materials/kawaii-twilight-sky.mms"
import { ui_unlit_material } from "../../materials/ui_unlit.mms"
import { sakura_tree_custom } from "../../plants/sakura_tree.mms"
import { box_mesh, box_solid } from "./shell.mms"

// What the puppy room's windows look out on, one storey down: a suburban
// street running across in front of the house, with two houses across it.
// To the left the street turns right, away from the house, and turns right
// again to run behind the left one of those two; three more houses stand
// along that bend. Cherry trees line the street.
//
// The sky (a pink to gold gradient) and the golden-green ground are always
// drawn. The street, houses and trees are drawn only while the local player
// stands within NEAR m of the window wall, inside the room: the windows'
// glow hides most of it anyway, and the windows are all in one line, so one
// zone covers them. Drawing only; nothing is built or removed.
//
// Unlit flat colours (ui_unlit): the room's lights stay indoors, and side
// faces are drawn a little darker to keep the shapes readable.
//
// The sky has two looks: the bedroom's pink and gold evening, and the pool
// rooms' bright golden day (set_golden(on); the scene switches it by room,
// since no window shows both).
//
// layout: see puppy_room.mms. player: the local player's movement root.
// Returns { root, sky, set_golden(on) }.

let NEAR = 1.5
let GROUND = [0.70, 0.78, 0.38]
let ASPHALT = [0.46, 0.46, 0.50]
let SIDEWALK = [0.82, 0.80, 0.76]
let TRIM = [0.98, 0.97, 0.95]
let GLASS = [0.66, 0.76, 0.88]
let DOOR = [0.62, 0.40, 0.36]
let STREET_WIDTH = 6.0
let SIDEWALK_WIDTH = 8.4
let HOUSE = [8.0, 5.6, 7.0]
let EVENING = { low_color = [1.0, 0.86, 0.56] middle_color = [1.0, 0.84, 0.76] high_color = [0.99, 0.80, 0.88]
    cloud_color = [1.0, 0.95, 0.92] }
let GOLDEN = { low_color = [1.0, 0.90, 0.58] middle_color = [1.0, 0.92, 0.66] high_color = [1.0, 0.96, 0.80]
    cloud_color = [1.0, 1.0, 0.96] }

fn shade(color, amount) { return [color[0] * amount, color[1] * amount, color[2] * amount] }

// The street's centre line, its bends as 10 degree steps.
fn street_points() {
    let points = [[40.0, -14.0], [-18.0, -14.0]]
    for k in range(1, 10) {
        let a = Math.pi / 2.0 + k * Math.pi / 18.0
        points.push([-18.0 + 6.0 * Math.cos(a), -20.0 + 6.0 * Math.sin(a)])
    }
    points.push([-24.0, -34.0])
    for k in range(1, 10) {
        let a = Math.pi + k * Math.pi / 18.0
        points.push([-18.0 + 6.0 * Math.cos(a), -34.0 + 6.0 * Math.sin(a)])
    }
    points.push([2.0, -40.0])
    return points
}

// One flat box per segment, a little longer so the bends close.
fn ribbon(points, width, y, thickness, color) {
    return T {
        for i in range(len(points) - 1) {
            let a = points[i]
            let b = points[i + 1]
            let dx = b[0] - a[0]
            let dz = b[1] - a[1]
            let length = Math.sqrt(dx * dx + dz * dz)
            // Turning about +Y by yaw takes local +X to (cos, 0, -sin).
            T.position((a[0] + b[0]) / 2.0, y, (a[1] + b[1]) / 2.0).rotation(0.0, Math.atan2(-dz, dx), 0.0)
                .scale(length + 0.6, thickness, width) {
                R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
            }
        }
    }
}

// A two-storey house with a 45 degree gable roof, its front (door and four
// windows) toward local +z.
fn house(spot, yaw, siding, roof) {
    let w = HOUSE[0]
    let h = HOUSE[1]
    let d = HOUSE[2]
    let side = shade(siding, 0.84)
    let back_roof = shade(roof, 0.8)
    let slab = d / 2.0 / Math.cos(Math.pi / 4.0) + 0.5
    return T.position(spot[0], spot[1], spot[2]).rotation(0.0, yaw, 0.0) {
        box_mesh([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, h, d / 2.0], siding)
        box_mesh([-w / 2.0 - 0.02, 0.0, -d / 2.0], [-w / 2.0, h, d / 2.0], side)
        box_mesh([w / 2.0, 0.0, -d / 2.0], [w / 2.0 + 0.02, h, d / 2.0], side)
        // Gable: a square prism turned 45 degrees, its lower half in the body.
        T.position(0.0, h, 0.0).rotation(Math.pi / 4.0, 0.0, 0.0).scale(w, d / Math.sqrt(2.0), d / Math.sqrt(2.0)) {
            R.cube() { C.rgba(side[0], side[1], side[2], 1.0) }
        }
        T.position(0.0, h + d / 4.0 + 0.1, d / 4.0).rotation(Math.pi / 4.0, 0.0, 0.0).scale(w + 0.6, 0.16, slab) {
            R.cube() { C.rgba(roof[0], roof[1], roof[2], 1.0) }
        }
        T.position(0.0, h + d / 4.0 + 0.1, -d / 4.0).rotation(-Math.pi / 4.0, 0.0, 0.0).scale(w + 0.6, 0.16, slab) {
            R.cube() { C.rgba(back_roof[0], back_roof[1], back_roof[2], 1.0) }
        }
        box_mesh([w / 4.0 - 0.3, h * 0.8, -1.0], [w / 4.0 + 0.4, h + d / 2.0 + 0.4, -0.2], shade(roof, 0.9))
        // Door, windows and their trim on the front.
        box_mesh([-0.55, 0.0, d / 2.0], [0.55, 2.2, d / 2.0 + 0.04], TRIM)
        box_mesh([-0.45, 0.0, d / 2.0], [0.45, 2.1, d / 2.0 + 0.06], DOOR)
        for x in [-w / 4.0 - 0.4, w / 4.0 + 0.4] {
            for y in [1.0, 3.6] {
                box_mesh([x - 0.8, y - 0.1, d / 2.0], [x + 0.8, y + 1.5, d / 2.0 + 0.04], TRIM)
                box_mesh([x - 0.7, y, d / 2.0], [x + 0.7, y + 1.3, d / 2.0 + 0.06], GLASS)
            }
        }
        // A driveway out to the street.
        box_mesh([w / 2.0 - 3.2, 0.0, d / 2.0], [w / 2.0 - 0.4, 0.02, d / 2.0 + 5.0], SIDEWALK)
    }
}

export fn puppy_room_outside(layout, player) {
    let y = layout.outside_y
    let unlit = ui_unlit_material()
    let wood = ui_unlit_material()
    let blossoms = ui_unlit_material()
    let sky_material = kawaii_twilight_sky_material({
        low_color = EVENING.low_color low_point = -0.1
        middle_color = EVENING.middle_color middle_point = 0.18
        high_color = EVENING.high_color high_point = 0.9
        cloud_color = EVENING.cloud_color cloud_strength = 0.25
        moon_strength = 0.0 moon_radius = 0.0 glow_strength = 0.0
    })
    let sky = kawaii_twilight_sky_with_material(sky_material)
    fn set_golden(on) {
        let look = EVENING
        if on { look = GOLDEN }
        for field in ["low_color", "middle_color", "high_color", "cloud_color"] { sky_material.set_input(field, look[field]) }
    }
    let points = street_points()
    let houses = [
        { spot = [-6.0, y, -24.0] yaw = 0.0 siding = [0.72, 0.88, 0.80] roof = [0.52, 0.36, 0.40] },
        { spot = [8.0, y, -24.0] yaw = 0.0 siding = [0.96, 0.90, 0.66] roof = [0.40, 0.40, 0.50] },
        { spot = [-31.0, y, -15.0] yaw = Math.pi / 2.0 siding = [0.82, 0.76, 0.92] roof = [0.46, 0.34, 0.46] },
        { spot = [-31.0, y, -28.0] yaw = Math.pi / 2.0 siding = [0.70, 0.82, 0.94] roof = [0.36, 0.40, 0.52] },
        { spot = [-16.0, y, -28.0] yaw = -Math.pi / 2.0 siding = [0.98, 0.80, 0.70] roof = [0.50, 0.38, 0.34] },
    ]
    let trees = [[-3.0, -19.2], [13.0, -19.2], [-12.0, -8.8], [6.0, -8.8], [-20.0, -24.0]]
    let detail = T {
        name = "puppy_room_outside_detail"
        CombineMesh {
            name = "puppy_room_street"
            unlit
            ribbon(points, SIDEWALK_WIDTH, y + 0.01, 0.02, SIDEWALK)
            ribbon(points, STREET_WIDTH, y + 0.02, 0.02, ASPHALT)
        }
        CombineMesh {
            name = "puppy_room_houses"
            unlit
            for spec in houses { house(spec.spot, spec.yaw, spec.siding, spec.roof) }
        }
        for spot in trees {
            T.position(spot[0], y, spot[1]).scale(3.0, 3.0, 3.0) { sakura_tree_custom(3, 1.15, 0.24, wood, blossoms) }
        }
    }
    detail.set_rendered(false)
    let r = layout.room
    let near = Zone.cube([(r[1] - r[0]) / 2.0, layout.height / 2.0, NEAR / 2.0]).enable_events() {
        name = "puppy_room_window_strip"
    }
    on(near, "ZoneEntered", fn(event) { if event.movement_target == player { detail.set_rendered(true) } })
    on(near, "ZoneExited", fn(event) { if event.movement_target == player { detail.set_rendered(false) } })
    let root = T {
        name = "puppy_room_outside"
        Raycastable.disabled()
        T.position(0.0, y - 0.05, -20.0).scale(200.0, 0.1, 200.0) {
            unlit
            R.cube() { C.rgba(GROUND[0], GROUND[1], GROUND[2], 1.0) }
        }
        box_solid([-100.0, y - 0.1, -120.0], [100.0, y, r[2] - layout.wall])
        detail
        T.position((r[0] + r[1]) / 2.0, layout.height / 2.0, r[2] + NEAR / 2.0) { near }
    }
    return { root = root sky = sky set_golden = set_golden }
}

import { anime_surface } from "./materials/anime_surface.mms"
import { ground_surface } from "./materials/ground_surfaces.mms"
import { radio_morning_halt } from "./radio_morning_halt.mms"

// Radio Morning's pickup road: four lanes from the pickup deck by the
// spawn, west between the north tower and the north-west block, climbing
// as it goes, to a straight crossing: north, at right angles to the lower
// line, into the parking lot of the outdoor halt (radio_morning_halt.mms),
// where the train stops at the west end of its line, and south down the
// side street (radio_morning_side_street.mms), in line with it. West of the
// crossing the road runs on past the lot for EXTEND m, so a truck that runs
// wide of the turn stays on it. Along the climb it drifts south, so by the
// lot its north edge meets the lot's south edge.
// options: track_z, platform_top (the car floor's height), halt_x0,
// halt_x1 (the halt platform's ends along the line), narrow (default true:
// the road narrows to fit between the north tower and the north-west block;
// false where those blocks aren't built, as in Radio Morning Simple),
// shift_z (moves the road, pickup deck, apron and spawns along z with the
// spawn platform: Simple's are 30 m further from the station), crossing
// (true: the crossing is a four-way, with an unfinished arm south as long
// as the one west, where the side street would leave).
// The deck is concrete (ground_surfaces' faint "road" kind) painted dark grey.
// The road is drawn in chunks of about CHUNK m, each with its own LOD: the
// deck and its markings, nothing from HIDE m. The markings have their own:
// from DASHES m off the yellow centre line is solid (the white lane lines
// go), and from SOLID m it goes too. Collision stays at every distance. The
// graphics settings' LOD distance scale moves all of them.
// Returns { root, points (the truck's route), approach (on foot: the route,
// the step and onto the platform), waits (a spot per raider on the
// platform), halt_spot (the halt platform's middle), parking, deck, apron
// (between the spawn platform and the road: [x0, x1, z0, z1]), spawns,
// disembark(p, offset), side_street ({ junction, road_half }: where a
// street can leave the road's south side across from the lot, for
// radio_morning_side_street), surface_y(x) (the main road's height at x,
// west of the pickup deck) }.
let CHUNK = 50.0
let HIDE = 220.0
let DASHES = 28.0
let SOLID = 120.0
// Consecutive pieces overlap at their joints (a turn would leave a gap), so
// every other piece is drawn this much lower: where two overlap, one draws.
// Collision stays level.
let JOINT_DROP = 0.015
let LANES = 4
let LANE_WIDTH = 3.0
// How far the road runs on west of the crossing.
let EXTEND = 40.0

type RadioMorningRoadOptions = {
    track_z: f32
    platform_top: f32
    halt_x0: f32
    halt_x1: f32
    narrow?: bool   // default true
    shift_z?: f32   // default 0
    crossing?: bool   // default false
}

export fn radio_morning_road(options: RadioMorningRoadOptions) -> any {
    let material = anime_surface()
    let concrete = ground_surface("road", "middle")
    let shift = 0.0
    if options["shift_z"] != null { shift = options.shift_z }
    let paint = [0.28, 0.30, 0.33, 1.0]
    let width = LANES * LANE_WIDTH
    let parking = [7.0, 0.0, 10.5 + shift]
    let halt = radio_morning_halt({ x0 = options.halt_x0 x1 = options.halt_x1 track_z = options.track_z
        platform_top = options.platform_top })
    let lot_top = halt.lot_top
    let radius = 7.0
    let turn_x = halt.park[0] + radius
    // West of the deck the road runs between the north tower (its face at
    // z 9.75) and the ring block beyond it (from z 14.5), narrowed to fit.
    let road_z = 12.0 + shift
    let narrow = 4.4
    let narrows = options["narrow"] != false
    let east_width = width
    if narrows { east_width = narrow }
    // By the lot: the road's north edge on the lot's south edge.
    let west_z = Math.min(road_z, halt.lot[2] - width / 2.0)
    // The pickup deck beside the centre, at its height: [x, z] centre and size.
    let pickup_deck = { at = [7.0, 11.5 + shift] size = [10.0, 11.2] }
    // The spawn platform (the centre, x -10 to 10, its north edge at z 6)
    // joins the road directly: an apron from its north edge to the road's
    // south edge, west of the pickup deck. [x0, x1, z0, z1].
    // (At least half a metre deep, overlapping a wide road's edge.)
    let apron = [-10.0, pickup_deck.at[0] - pickup_deck.size[0] / 2.0, 6.0 + shift, Math.max(6.5 + shift, road_z - east_width / 2.0)]
    let route = [parking, [-12.0, 0.0, road_z]]
    // The long climb west, in pieces of at most CHUNK m.
    let climb = -12.0 - turn_x
    let pieces = Math.max(1, Math.ceil(climb / CHUNK))
    for k in range(1, pieces + 1) {
        let t = k / pieces
        route.push([-12.0 - climb * t, lot_top * t, road_z + (west_z - road_z) * t])
    }
    for i in range(1, 7) {
        let angle = i * Math.pi / 12.0
        route.push([turn_x - radius * Math.sin(angle), lot_top, west_z + radius * (1.0 - Math.cos(angle))])
    }
    // The truck's turn stays a curve within the crossing; the drawn road
    // is straight: on west through the crossing and EXTEND m past it, and
    // a straight link north from it to the lot where there's a gap between
    // them (the rest of the way is the lot).
    let crossing_x = halt.park[0]
    let drawn = []
    for i in range(len(route) - 7) { drawn.push([route[i], route[i + 1]]) }
    drawn.push([route[len(route) - 7], [crossing_x - width / 2.0 - EXTEND, lot_top, west_z]])
    if halt.lot[2] - (west_z + width / 2.0) > 0.05 {
        drawn.push([[crossing_x, lot_top, west_z + width / 2.0], [crossing_x, lot_top, halt.lot[2]]])
    }
    if options["crossing"] == true {
        drawn.push([[crossing_x, lot_top, west_z - width / 2.0], [crossing_x, lot_top, west_z - width / 2.0 - EXTEND]])
    }
    route.push(halt.park)
    let points = route
    let spans = []
    for pair in drawn {
        let drop = 0.0
        if len(spans) % 2 == 1 { drop = JOINT_DROP }
        let a = pair[0]
        let b = pair[1]
        let dx = b[0] - a[0]
        let dy = b[1] - a[1]
        let dz = b[2] - a[2]
        let run = Math.sqrt(dx * dx + dz * dz)
        let deck_width = width
        // Narrow past the north tower (x -11.25 to -15.75).
        if narrows && a[0] > -20.0 { deck_width = narrow }
        spans.push({ center = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0] width = deck_width
            yaw = Math.atan2(-dz, dx) pitch = Math.atan2(dy, run) length = Math.sqrt(run * run + dy * dy) drop = drop })
    }
    fn deck(span: any) -> any {
        return T.position(span.center[0], span.center[1], span.center[2]).rotation(0.0, span.yaw, 0.0) {
            T.rotation(0.0, 0.0, span.pitch) {
                T.position(0.0, -0.18 - span.drop, 0.0).scale(span.length + 0.80, 0.36, span.width) {
                    R.cube() { C.rgba(paint[0], paint[1], paint[2], paint[3]) }
                }
                T.position(0.0, -0.18, 0.0).scale(span.length + 0.80, 0.36, span.width) {
                    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.25) {} }
                }
            }
        }
    }
    // A dashed yellow centre line and, where the road is wide enough for
    // its lanes, dashed white lines between the lanes each side; further off
    // a solid centre line, a little higher off the deck (depth precision).
    fn markings(span: any) -> any {
        let count = Math.max(1, Math.floor(span.length / 3.0))
        let lines = [[0.0, [0.92, 0.76, 0.27]]]
        if span.width >= LANES * LANE_WIDTH - 0.01 {
            for k in range(1, LANES / 2) {
                lines.push([k * LANE_WIDTH, [0.90, 0.90, 0.88]])
                lines.push([-k * LANE_WIDTH, [0.90, 0.90, 0.88]])
            }
        }
        return T.position(span.center[0], span.center[1], span.center[2]).rotation(0.0, span.yaw, 0.0) {
            LOD.radius(span.length / 2.0) {
                T.rotation(0.0, 0.0, span.pitch) {
                    CombineMesh {
                        name = "radio_morning_road_markings"
                        material
                        for line in lines {
                            for i in range(count) {
                                let x = ((i + 0.5) / count - 0.5) * span.length
                                T.position(x, 0.008 - span.drop, line[0]).scale(0.5 * span.length / count, 0.006, 0.10) {
                                    R.cube() { C.rgba(line[1][0], line[1][1], line[1][2], 1.0) }
                                }
                            }
                        }
                    }
                }
                LOD.level(DASHES) {
                    T.rotation(0.0, 0.0, span.pitch) {
                        T.position(0.0, 0.02 - span.drop, 0.0).scale(span.length, 0.006, 0.12) {
                            name = "radio_morning_road_centre_line"
                            R.cube() { material C.rgba(lines[0][1][0], lines[0][1][1], lines[0][1][2], 1.0) }
                        }
                    }
                }
                LOD.level(SOLID) {}
            }
        }
    }
    // Consecutive spans grouped into chunks of about CHUNK m.
    let chunks = []
    let current = { spans = [] length = 0.0 }
    for span in spans {
        current.spans.push(span)
        current.length = current.length + span.length
        if current.length >= CHUNK * 0.9 {
            chunks.push(current)
            current = { spans = [] length = 0.0 }
        }
    }
    if len(current.spans) > 0 { chunks.push(current) }
    fn chunk_lod(chunk: any) -> any {
        let c = [0.0, 0.0, 0.0]
        for span in chunk.spans { for k in range(3) { c[k] = c[k] + span.center[k] / len(chunk.spans) } }
        let radius = 0.0
        for span in chunk.spans {
            let dx = span.center[0] - c[0]
            let dz = span.center[2] - c[2]
            radius = Math.max(radius, Math.sqrt(dx * dx + dz * dz) + span.length / 2.0)
        }
        return T.position(c[0], c[1], c[2]) {
            LOD.radius(radius) {
                T.position(-c[0], -c[1], -c[2]) {
                    CombineMesh.keep_transforms() {
                        name = "radio_morning_road_deck"
                        concrete.material
                        Texture.with_uri(concrete.uri)
                        TextureFiltering.linear()
                        for span in chunk.spans { deck(span) }
                    }
                    for span in chunk.spans { markings(span) }
                }
                LOD.level(HIDE) {}
            }
        }
    }
    let root = T {
        name = "radio_morning_road"
        Raycastable.disabled()
        CombineMesh.keep_transforms() {
            name = "radio_morning_pickup_deck"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            T.position(pickup_deck.at[0], -0.18, pickup_deck.at[1]).scale(pickup_deck.size[0], 0.36, pickup_deck.size[1]) {
                R.cube() { C.rgba(paint[0], paint[1], paint[2], paint[3]) }
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.25) {} }
            }
            T.position((apron[0] + apron[1]) / 2.0, -0.18, (apron[2] + apron[3]) / 2.0).scale(apron[1] - apron[0], 0.36, apron[3] - apron[2]) {
                R.cube() { C.rgba(paint[0], paint[1], paint[2], paint[3]) }
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.25) {} }
            }
        }
        for chunk in chunks { chunk_lod(chunk) }
        halt.root
    }
    // On foot: the road as far as the turn's middle, then up the lot beside
    // the parking bays (not through the truck's spot, where a parked truck
    // stood in the way and walkers stalled behind it), up the step and onto
    // the platform.
    let approach = []
    for i in range(len(points) - 3) { approach.push(points[i]) }
    let lane_x = halt.park[0] + 4.5
    approach.push([lane_x, lot_top, halt.park[2] - 4.0])
    approach.push([lane_x, lot_top, halt.steps[2] - 0.8])
    approach.push([lane_x, halt.steps[1], halt.steps[2]])
    approach.push([lane_x, options.platform_top, halt.steps[2] + 0.9])
    return { root = root points = points approach = approach waits = halt.waits halt_spot = halt.spot parking = parking
        deck = [pickup_deck.at[0] - pickup_deck.size[0] / 2.0, pickup_deck.at[0] + pickup_deck.size[0] / 2.0,
            pickup_deck.at[1] - pickup_deck.size[1] / 2.0, pickup_deck.at[1] + pickup_deck.size[1] / 2.0]
        apron = apron
        spawns = [[3.5, 0.0, 8.3 + shift], [3.5, 0.0, 13.5 + shift], [6.0, 0.0, 15.0 + shift], [4.5, 0.0, 16.4 + shift]]
        surface_y = fn(x) { return lot_top * Math.clamp((-12.0 - x) / climb, 0.0, 1.0) }
        disembark = fn(p, offset) { return halt.alight(offset) }
        // In line with the link north into the lot, across the road.
        side_street = { junction = [crossing_x, lot_top, west_z] road_half = width / 2.0 } }
}

import { anime_surface } from "./materials/anime_surface.mms"
import { radio_morning_halt } from "./radio_morning_halt.mms"

// Radio Morning's pickup road: from the pickup deck by the spawn, west
// between the north tower and the north-west block, climbing as it goes,
// then a turn north, at right angles to the lower line, into the
// parking lot of the outdoor halt (radio_morning_halt.mms), where the
// train stops at the west end of its line.
// options: track_z, platform_top (the car floor's height), halt_x0,
// halt_x1 (the halt platform's ends along the line).
// Returns { root, points (the truck's route), approach (on foot: the route,
// the step and onto the platform), waits (a spot per raider on the
// platform), parking, deck, spawns, disembark(p, offset) }.
export fn radio_morning_road(options) {
    let material = anime_surface()
    let paint = [0.28, 0.30, 0.33, 1.0]
    let width = 6.6
    let parking = [7.0, 0.0, 10.5]
    let halt = radio_morning_halt({ x0 = options.halt_x0 x1 = options.halt_x1 track_z = options.track_z
        platform_top = options.platform_top })
    let lot_top = halt.lot_top
    let radius = 7.0
    let turn_x = halt.park[0] + radius
    // West of the deck the road runs between the north tower (its face at
    // z 9.75) and the ring block beyond it (from z 14.5), narrowed to fit.
    let road_z = 12.0
    let narrow = 4.4
    // The pickup deck beside the centre, at its height: [x, z] centre and size.
    let pickup_deck = { at = [7.0, 11.5] size = [10.0, 11.2] }
    let route = [parking, [-12.0, 0.0, road_z], [turn_x, lot_top, road_z]]
    for i in range(1, 7) {
        let angle = i * Math.pi / 12.0
        route.push([turn_x - radius * Math.sin(angle), lot_top, road_z + radius * (1.0 - Math.cos(angle))])
    }
    // The road's drawn end: the rest of the way is the lot.
    let drawn = len(route)
    route.push(halt.park)
    let points = route
    let spans = []
    for i in range(drawn - 1) {
        let a = route[i]
        let b = route[i + 1]
        let dx = b[0] - a[0]
        let dy = b[1] - a[1]
        let dz = b[2] - a[2]
        let run = Math.sqrt(dx * dx + dz * dz)
        let deck_width = width
        if i < 2 { deck_width = narrow }
        spans.push({ center = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0] width = deck_width
            yaw = Math.atan2(-dz, dx) pitch = Math.atan2(dy, run) length = Math.sqrt(run * run + dy * dy) })
    }
    fn deck(span) {
        return T.position(span.center[0], span.center[1], span.center[2]).rotation(0.0, span.yaw, 0.0) {
            T.rotation(0.0, 0.0, span.pitch) {
                T.position(0.0, -0.18, 0.0).scale(span.length + 0.80, 0.36, span.width) {
                    R.cube() { material C.rgba(paint[0], paint[1], paint[2], paint[3]) }
                    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.25) {} }
                }
            }
        }
    }
    fn markings(span) {
        let count = Math.max(1, Math.floor(span.length / 3.0))
        return T.position(span.center[0], span.center[1], span.center[2]).rotation(0.0, span.yaw, 0.0) {
            LOD.radius(span.length / 2.0) {
                LOD.level(28.0) {}
                T.rotation(0.0, 0.0, span.pitch) {
                    CombineMesh {
                        name = "radio_morning_road_markings"
                        material
                        for i in range(count) {
                            let x = ((i + 0.5) / count - 0.5) * span.length
                            T.position(x, 0.008, 0.0).scale(0.5 * span.length / count, 0.006, 0.10) {
                                R.cube() { C.rgba(0.92, 0.76, 0.27, 1.0) }
                            }
                        }
                    }
                }
            }
        }
    }
    let root = T {
        name = "radio_morning_road"
        Raycastable.disabled()
        CombineMesh.keep_transforms() {
            name = "radio_morning_road_deck"
            material
            T.position(pickup_deck.at[0], -0.18, pickup_deck.at[1]).scale(pickup_deck.size[0], 0.36, pickup_deck.size[1]) {
                R.cube() { C.rgba(paint[0], paint[1], paint[2], paint[3]) }
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.25) {} }
            }
            for span in spans { deck(span) }
        }
        for span in spans { markings(span) }
        halt.root
    }
    let approach = []
    for p in points { approach.push(p) }
    approach.push(halt.steps)
    approach.push([halt.steps[0], options.platform_top, halt.steps[2] + 0.9])
    return { root = root points = points approach = approach waits = halt.waits parking = parking
        deck = [pickup_deck.at[0] - pickup_deck.size[0] / 2.0, pickup_deck.at[0] + pickup_deck.size[0] / 2.0,
            pickup_deck.at[1] - pickup_deck.size[1] / 2.0, pickup_deck.at[1] + pickup_deck.size[1] / 2.0]
        spawns = [[3.5, 0.0, 8.3], [3.5, 0.0, 13.5], [6.0, 0.0, 15.0], [4.5, 0.0, 16.4]]
        disembark = fn(p, offset) { return halt.alight(offset) } }
}

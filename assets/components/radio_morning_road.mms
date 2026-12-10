import { anime_surface } from "./materials/anime_surface.mms"

export fn radio_morning_road(rail_bed, portal, track_z, platform_top) {
    let material = anime_surface()
    let paint = [0.28, 0.30, 0.33, 1.0]
    let width = 6.6
    let parking = [7.0, 0.0, 10.5]
    let turn_x = portal - 4.6
    let radius = 8.5
    // West of the deck the road runs between the north tower (its face at
    // z 9.75) and the ring block beyond it (from z 14.5), narrowed to fit,
    // and climbs only after passing under the truss between them.
    let road_z = 12.0
    let narrow = 4.4
    // The pickup deck beside the centre, at its height: [x, z] centre and size.
    let pickup_deck = { at = [7.0, 11.5] size = [10.0, 11.2] }
    let route = [parking, [-12.0, 0.0, road_z], [turn_x, rail_bed, road_z]]
    for i in range(1, 7) {
        let angle = i * Math.pi / 12.0
        route.push([turn_x - radius * Math.sin(angle), rail_bed, road_z + radius * (1.0 - Math.cos(angle))])
    }
    route.push([turn_x - radius, rail_bed, track_z - radius])
    for i in range(1, 7) {
        let angle = i * Math.pi / 12.0
        route.push([turn_x - radius * Math.cos(angle), rail_bed, track_z - radius * (1.0 - Math.sin(angle))])
    }
    route.push([portal + 0.2, rail_bed, track_z])
    let points = []
    for p in route { points.push(p) }
    points.push([-21.0, rail_bed, track_z])
    points.push([-13.0, rail_bed, track_z])

    let spans = []
    for i in range(len(route) - 1) {
        let a = route[i]
        let b = route[i + 1]
        let dx = b[0] - a[0]
        let dy = b[1] - a[1]
        let dz = b[2] - a[2]
        let run = Math.sqrt(dx * dx + dz * dz)
        let deck_width = width
        if i < 2 { deck_width = narrow }
        if i == len(route) - 2 { deck_width = 5.6 }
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
    }
    let approach = []
    for p in points { approach.push(p) }
    approach.push([-13.0, platform_top, track_z + 2.8])
    return { root = root points = points approach = approach parking = parking
        deck = [pickup_deck.at[0] - pickup_deck.size[0] / 2.0, pickup_deck.at[0] + pickup_deck.size[0] / 2.0,
            pickup_deck.at[1] - pickup_deck.size[1] / 2.0, pickup_deck.at[1] + pickup_deck.size[1] / 2.0]
        spawns = [[3.5, 0.0, 8.3], [3.5, 0.0, 13.5], [6.0, 0.0, 15.0], [4.5, 0.0, 16.4]]
        disembark = fn(p, offset) { return [p[0] + offset, platform_top, track_z + 2.8] } }
}

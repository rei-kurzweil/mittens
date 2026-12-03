import { ship_box } from "./ship_parts.mms"

// The porcelain as one surface of revolution (oval by scaling Z): up the
// outside from a flared foot, round the pedestal's waist, out to the bowl,
// over a bevelled rim and down the inside to the trap. Each point is
// [radius, height]; the surface faces out while the profile climbs and in
// while it descends (R.lathe).
let BODY = [
    [0.165, 0.0], [0.150, 0.015], [0.132, 0.06], [0.122, 0.14], [0.125, 0.22],
    [0.150, 0.29], [0.190, 0.35], [0.215, 0.40], [0.224, 0.43],
    // The rim: a rounded bevel outside, a flat top, a rounded lip inside.
    [0.226, 0.448], [0.221, 0.461], [0.210, 0.468], [0.196, 0.468], [0.186, 0.462], [0.181, 0.450],
    [0.172, 0.41], [0.150, 0.36], [0.115, 0.315], [0.075, 0.285], [0.035, 0.272], [0.0, 0.270],
]
// The water's surface: a disc just inside the bowl's wall at that height.
let WATER_Y = 0.335
let WATER_RADIUS = 0.13

// Forward is -Z, tank behind the bowl on +Z. All dimensions are metres.
export fn toilet() {
    return T {
        name = "toilet"
        CombineMesh {
            Material(MaterialDefinition.anime())
            T.position(0.0, 0.0, -0.06).scale(1.0, 1.0, 1.3) {
                R.lathe(BODY, 40) { C.rgba(0.87, 0.89, 0.82, 1.0) }
                T.position(0.0, WATER_Y, 0.0).rotation(-Math.pi/2.0, 0.0, 0.0).scale(WATER_RADIUS * 2.0, WATER_RADIUS * 2.0, 1.0) {
                    R.circle_2d() { C.rgba(0.24, 0.37, 0.39, 1.0) }
                }
                // The seat rests on the rim.
                T.position(0.0, 0.468 + 0.022, 0.0) {
                    R.helix_tube(0.198, 0.022, 0.0, 0.0, Math.pi*2.0, 40, 10) { C.rgba(0.96, 0.95, 0.89, 1.0) }
                }
            }
            ship_box([0.0, 0.73, 0.32], [0.48, 0.48, 0.18], [0.87, 0.89, 0.82])
            ship_box([0.0, 0.98, 0.32], [0.50, 0.035, 0.20], [0.96, 0.95, 0.89])
            ship_box([0.12, 1.005, 0.32], [0.07, 0.02, 0.055], [0.55, 0.62, 0.61])
            ship_box([-0.255, 0.84, 0.30], [0.035, 0.04, 0.11], [0.55, 0.62, 0.61])
        }
        // Keep contact topology outside the disposable visual batch.
        T.position(0.0, 0.25, -0.02) {
            Zone.cube([0.23, 0.25, 0.31]) { Collidable.static().friction(0.8) {} }
        }
        T.position(0.0, 0.73, 0.32) {
            Zone.cube([0.24, 0.24, 0.09]) { Collidable.static().friction(0.8) {} }
        }
    }
}

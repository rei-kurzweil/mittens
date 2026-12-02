import { anime_surface } from "../materials/anime_surface.mms"

// A rolling stool: a round seat on a post, a small backrest on a bent bar
// behind it, and a five-legged star base with a cylinder wheel at each tip.
// The origin is on the floor under the post; the seat faces +Z.
// options (all optional): name, seat_height (0.55), color, frame ([r, g, b]).
export fn rolling_stool(options) {
    let name = "rolling_stool"
    let seat_height = 0.55
    let color = [0.24, 0.27, 0.34]
    let frame = [0.66, 0.67, 0.70]
    if options {
        if options["name"] != null { name = options.name }
        if options["seat_height"] != null { seat_height = options.seat_height }
        if options["color"] != null { color = options.color }
        if options["frame"] != null { frame = options.frame }
    }
    let material = anime_surface()
    let wheel_y = 0.03
    let leg_y = 0.075
    return T {
        name = name
        CombineMesh {
            material
            // R.cylinder runs from its origin up +Y.
            T.position(0.0, leg_y, 0.0).scale(0.05, seat_height - leg_y - 0.06, 0.05) {
                R.cylinder() { C.rgba(frame[0], frame[1], frame[2], 1.0) }
            }
            T.position(0.0, seat_height - 0.06, 0.0).scale(0.42, 0.07, 0.42) {
                R.cylinder() { C.rgba(color[0], color[1], color[2], 1.0) }
            }
            // The backrest: a bar up from the seat's back edge, the pad on it.
            T.position(0.0, seat_height + 0.12, -0.2).scale(0.04, 0.28, 0.03) {
                R.cube() { C.rgba(frame[0], frame[1], frame[2], 1.0) }
            }
            T.position(0.0, seat_height + 0.3, -0.21).rotation(-0.12, 0.0, 0.0).scale(0.34, 0.16, 0.05) {
                R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
            }
            for i in range(5) {
                T.rotation(0.0, i * 2.0 * Math.pi / 5.0, 0.0) {
                    // A leg out along +X, a wheel under its tip (on its side).
                    T.position(0.16, leg_y, 0.0).scale(0.3, 0.03, 0.04) {
                        R.cube() { C.rgba(frame[0], frame[1], frame[2], 1.0) }
                    }
                    T.position(0.29, wheel_y, -0.02).rotation(Math.pi / 2.0, 0.0, 0.0).scale(0.06, 0.04, 0.06) {
                        R.cylinder() { C.rgba(0.1, 0.1, 0.11, 1.0) }
                    }
                }
            }
        }
        T.position(0.0, seat_height / 2.0, 0.0) {
            Zone.cube([0.22, seat_height / 2.0, 0.22]) { Collidable.static().friction(0.8) {} }
        }
    }
}

import { glow_ray } from "./materials/glow_splat.mms"

// Shafts of light pouring from a rectangle: gaussian ray splats (glow_ray,
// about aspect times longer than wide) starting from points on the rectangle
// and heading within an angular range of local +Z, so together they spread as
// they go. The rectangle is width x height in the local XY plane, centred on
// the origin; aim the parent so +Z points where the light lands.
//
// Each ray's centre falls between near and far metres along its direction,
// so the rays fill the shaft from near - length / 2 to far + length / 2.
// Further rays are dimmer, down to alpha * fade at far.
//
// - randomness (0 to 1): 0 lays the rays out evenly (a grid inside, even
//   steps around the outline), each heading outward in proportion to where
//   it starts, so the shaft fans cleanly, at even steps along it and all the
//   same length and brightness; 1 scatters starts, directions, steps, lengths
//   and brightness at random. Between, each ray is that far from its even
//   place toward its random one.
// - outline (0 to 1): the share of rays that start on the rectangle's edge
//   rather than across its whole area. 1 makes a hollow frame of light.
//
// Placement comes from seed, so the same spec gives the same rays.
//
// spec: { width, height, count, spread = [half angle across X, half angle
// across Y] (radians), near, far, length, aspect (10), color ([r, g, b]),
// alpha, fade (0.5), randomness (1), outline (0), seed (0) }.
//
// Returns a T of halos with no material: put it under a
// glow_ray_material(), shared with other rays so they draw together, and keep
// it out of raycasts (Raycastable.disabled()).

// Golden ratio steps: evenly spread along the shaft without lining up with
// the grid.
let STEP = 0.6180339887

fn unit(i, k, seed) {
    let raw = Math.sin(i * 12.9898 + k * 78.233 + seed * 37.719) * 43758.5453
    return raw - Math.floor(raw)
}

fn mix(a, b, t) { return a + (b - a) * t }

// The point a fraction s of the way round the rectangle's edge, starting at
// its lower left corner, as fractions [0..1] across and up.
fn around(s, width, height) {
    let perimeter = 2.0 * (width + height)
    let d = (s - Math.floor(s)) * perimeter
    if d < width { return [d / width, 0.0] }
    d = d - width
    if d < height { return [1.0, d / height] }
    d = d - height
    if d < width { return [1.0 - d / width, 1.0] }
    d = d - width
    return [0.0, 1.0 - d / height]
}

export fn sun_rays(spec) {
    let aspect = spec.aspect
    if aspect == null { aspect = 10.0 }
    let fade = spec.fade
    if fade == null { fade = 0.5 }
    let randomness = spec.randomness
    if randomness == null { randomness = 1.0 }
    let outline = spec.outline
    if outline == null { outline = 0.0 }
    let seed = spec.seed
    if seed == null { seed = 0.0 }
    let edge_count = Math.round(spec.count * outline)
    let inner_count = spec.count - edge_count
    let columns = Math.max(1, Math.round(Math.sqrt(inner_count * spec.width / Math.max(spec.height, 0.001))))
    let rows = Math.max(1, Math.ceil(inner_count / columns))
    let rays = []
    for i in range(spec.count) {
        // Start, as fractions across and up: randomness of the way from its
        // even place toward a random one. Edge rays mix their distance round
        // the edge instead, so they stay on it.
        let start_fraction = [0.0, 0.0]
        if i < edge_count {
            start_fraction = around(mix((i + 0.5) / edge_count, unit(i, 1, seed), randomness), spec.width, spec.height)
        } else {
            let j = i - edge_count
            let column = j - Math.floor(j / columns) * columns
            start_fraction = [mix((column + 0.5) / columns, unit(i, 1, seed), randomness),
                mix((Math.floor(j / columns) + 0.5) / rows, unit(i, 2, seed), randomness)]
        }
        let u = start_fraction[0]
        let v = start_fraction[1]
        // Evenly, a ray heads outward as far as it starts from the middle.
        let across = Math.tan(mix(u * 2.0 - 1.0, unit(i, 3, seed) * 2.0 - 1.0, randomness) * spec.spread[0])
        let up = Math.tan(mix(v * 2.0 - 1.0, unit(i, 4, seed) * 2.0 - 1.0, randomness) * spec.spread[1])
        let norm = Math.sqrt(across * across + up * up + 1.0)
        let dir = [across / norm, up / norm, 1.0 / norm]
        let step = i * STEP
        let f = mix(step - Math.floor(step), unit(i, 5, seed), randomness)
        let d = spec.near + (spec.far - spec.near) * f
        let alpha = spec.alpha * (1.0 + (fade - 1.0) * f) * (1.0 + 0.3 * randomness * (unit(i, 6, seed) * 2.0 - 1.0))
        let start = [(u - 0.5) * spec.width, (v - 0.5) * spec.height]
        // Turning about +Y by yaw takes local +X to (cos, 0, -sin); turning
        // about +Z by pitch first lifts it toward +Y.
        rays.push({ position = [start[0] + dir[0] * d, start[1] + dir[1] * d, dir[2] * d]
            yaw = Math.atan2(-dir[2], dir[0])
            pitch = Math.atan2(dir[1], Math.sqrt(dir[0] * dir[0] + dir[2] * dir[2]))
            length = spec.length * (1.0 + 0.2 * randomness * (unit(i, 7, seed) * 2.0 - 1.0))
            alpha = alpha })
    }
    return T {
        for ray in rays {
            T.position(ray.position[0], ray.position[1], ray.position[2]).rotation(0.0, ray.yaw, 0.0) {
                T.rotation(0.0, 0.0, ray.pitch) {
                    glow_ray(ray.length, aspect, [spec.color[0], spec.color[1], spec.color[2], ray.alpha])
                }
            }
        }
    }
}

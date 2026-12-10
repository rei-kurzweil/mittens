import { glow_ray } from "./materials/glow_splat.mms"

// Shafts of light pouring from a rectangle: gaussian ray splats (glow_ray,
// about aspect times longer than wide) starting from random points on the
// rectangle and heading within an angular range of local +Z, so together they
// spread as they go. The rectangle is width x height in the local XY plane,
// centred on the origin; aim the parent so +Z points where the light lands.
//
// Each ray's centre falls between near and far metres along its direction,
// so the rays fill the shaft from near - length / 2 to far + length / 2.
// Further rays are dimmer, down to alpha * fade at far. Placement comes from
// seed, so the same spec gives the same rays.
//
// spec: { width, height, count, spread = [half angle across X, half angle
// across Y] (radians), near, far, length, aspect (10), color ([r, g, b]),
// alpha, fade (0.5), seed (0) }.
//
// Returns a T of halos with no material: put it under a
// glow_ray_material(), shared with other rays so they draw together, and keep
// it out of raycasts (Raycastable.disabled()).

fn unit(i, k, seed) {
    let raw = Math.sin(i * 12.9898 + k * 78.233 + seed * 37.719) * 43758.5453
    return raw - Math.floor(raw)
}

export fn sun_rays(spec) {
    let aspect = spec.aspect
    if aspect == null { aspect = 10.0 }
    let fade = spec.fade
    if fade == null { fade = 0.5 }
    let seed = spec.seed
    if seed == null { seed = 0.0 }
    let rays = []
    for i in range(spec.count) {
        let start = [(unit(i, 1, seed) - 0.5) * spec.width, (unit(i, 2, seed) - 0.5) * spec.height]
        let across = Math.tan((unit(i, 3, seed) * 2.0 - 1.0) * spec.spread[0])
        let up = Math.tan((unit(i, 4, seed) * 2.0 - 1.0) * spec.spread[1])
        let norm = Math.sqrt(across * across + up * up + 1.0)
        let dir = [across / norm, up / norm, 1.0 / norm]
        let f = unit(i, 5, seed)
        let d = spec.near + (spec.far - spec.near) * f
        let alpha = spec.alpha * (1.0 + (fade - 1.0) * f) * (0.7 + 0.6 * unit(i, 6, seed))
        // Turning about +Y by yaw takes local +X to (cos, 0, -sin); turning
        // about +Z by pitch first lifts it toward +Y.
        rays.push({ position = [start[0] + dir[0] * d, start[1] + dir[1] * d, dir[2] * d]
            yaw = Math.atan2(-dir[2], dir[0])
            pitch = Math.atan2(dir[1], Math.sqrt(dir[0] * dir[0] + dir[2] * dir[2]))
            length = spec.length * (0.8 + 0.4 * unit(i, 7, seed))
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

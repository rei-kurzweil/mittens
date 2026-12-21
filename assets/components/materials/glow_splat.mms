import { f32 } from "types"

// Additive glow halos: MaterialBase.splat() (assets/shaders/splat-mesh.vert).
// A halo is the built-in octagon whose X/Y scale is the shape and whose Z
// scale is the glow radius; the octagon skips the corners a quad would shade
// and discard. Every halo sharing one glow_material() and the octagon is one
// instanced draw. Its colour comes from C.rgba; alpha scales its
// brightness. Halos are depth-tested but never occlude, so place them a little
// in front of the surface they belong to, and keep them out of raycasts
// (Raycastable.disabled()): picking sees the unexpanded mesh.
let polynomial_definition = MaterialDefinition(MaterialBase.splat())
    .fragment("assets/shaders/splat-glow.frag")
    .inputs({ intensity: f32 })

let gaussian_definition = MaterialDefinition(MaterialBase.splat())
    .fragment("assets/shaders/splat-glow-gaussian.frag")
    .inputs({ intensity: f32 })

export fn glow_material(intensity: f32) -> any {
    if intensity == null { intensity = 1.0 }
    return Material(polynomial_definition).inputs({ intensity = intensity })
}

export fn gaussian_glow_material(intensity: f32) -> any {
    if intensity == null { intensity = 1.0 }
    return Material(gaussian_definition).inputs({ intensity = intensity })
}

// Materials shared by many short-lived splats (rocket flames, muzzle rays)
// must be owned by something that outlives them: a material's first parent
// owns it, later ones only share it, and removing the owner removes it. A
// bare statement doesn't give it a parent, so keep_shared attaches it to one
// lasting holder; every later use is an extra parent, and removing a flame
// leaves the material in place. Returns the material.
let keeper = { root = null }
export fn keep_shared(material: any) -> any {
    if !keeper.root {
        let root = T { name = "shared_glow_materials" }
        root
        keeper.root = root
    }
    // Bind with let so a component expression is built before attaching.
    let built = material
    keeper.root.attach(built)
    return built
}

// Thinner than the vertex stage's 1 mm threshold: no extent on that axis.
let flat = 0.0001

fn halo(width: f32, height: f32, radius: f32, color: any) -> any {
    let alpha = 1.0
    if len(color) > 3 { alpha = color[3] }
    return T.scale(width, height, radius) {
        R.octagon() { C.rgba(color[0], color[1], color[2], alpha) }
    }
}

// A halo around a point, turned square to each view.
export fn glow_point(radius: f32, color: any) -> any {
    return halo(flat, flat, radius, color)
}

// A halo around a segment along local X, turned about it to face each view.
export fn glow_line(length: f32, radius: f32, color: any) -> any {
    return halo(length, flat, radius, color)
}

// A halo around a rectangle in the local XY plane.
export fn glow_rect(width: f32, height: f32, radius: f32, color: any) -> any {
    return halo(width, height, radius, color)
}

// A soft elliptical splat in the local XY plane, width by height across,
// brightest at its centre and fading to zero at its rim.
export fn glow_ellipse(width: f32, height: f32, color: any) -> any {
    return halo(width, height, flat, color)
}

// Gaussian glow cones (assets/shaders/splat-cone.frag) for exhaust and
// muzzles. taper is the tip's radius as a fraction of the base's.
let cone_definition = MaterialDefinition(MaterialBase.splat())
    .fragment("assets/shaders/splat-cone.frag")
    .inputs({ intensity: f32, taper: f32 })

export fn glow_cone_material(intensity: f32, taper: f32) -> any {
    if intensity == null { intensity = 1.0 }
    if taper == null { taper = 0.3 }
    return Material(cone_definition).inputs({ intensity = intensity taper = taper })
}

// A cone from the local origin along local +Z, length long and radius wide at
// its base, under a glow_cone_material(). It turns about its axis to face each
// view, so seen straight down the axis it thins to a sliver.
export fn glow_cone(length: f32, radius: f32, color: any) -> any {
    // Turning -90 degrees about Y lays the line's local X along +Z.
    return T.position(0.0, 0.0, length * 0.5).rotation(0.0, -Math.pi / 2.0, 0.0) {
        halo(length, flat, radius, color)
    }
}

// Gaussian ray splats (assets/shaders/splat-ray.frag): one elongated gaussian
// ellipse per halo, for shafts of light (sun_rays.mms).
let ray_definition = MaterialDefinition(MaterialBase.splat())
    .fragment("assets/shaders/splat-ray.frag")
    .inputs({ intensity: f32 })

export fn glow_ray_material(intensity: f32) -> any {
    if intensity == null { intensity = 1.0 }
    return Material(ray_definition).inputs({ intensity = intensity })
}

// A ray along local X centred on the origin, length long and length / aspect
// wide, under a glow_ray_material(). It turns about its axis to face each
// view, so seen straight down the axis it shrinks to a round spot.
export fn glow_ray(length: f32, aspect: f32, color: any) -> any {
    let radius = length / (2.0 * aspect)
    return halo(Math.max(length - 2.0 * radius, 0.002), flat, radius, color)
}

import { glow_line } from "./materials/glow_splat.mms"

// A static square-section space truss.  The CombineMesh root deliberately owns
// every bar: phase-1 CombineMesh bakes these Renderables into one visual.

fn rail(x, y, z, length, thickness) {
    return T.position(x, y, z).scale(length, thickness, thickness) {
        R.cube() {}
    }
}

fn brace_xy(x, z, angle) {
    // Local X is the bar's long axis.  This spans one side of the square
    // section in the XY plane; the alternating angle makes triangular bays.
    return T.position(x, 0.0, z).rotation(0.0, 0.0, angle).scale(1.735, 0.10, 0.10) {
        R.cube() {}
    }
}

fn brace_xz(x, y, angle) {
    // The matching bracing on the XZ faces.
    return T.position(x, y, 0.0).rotation(0.0, angle, 0.0).scale(1.735, 0.10, 0.10) {
        R.cube() {}
    }
}

let TRUSS_BAY_WIDTH = 1.125

export fn truss_span(segment_count) {
    return segment_count * TRUSS_BAY_WIDTH
}

// Raw bars, so several spans can share one CombineMesh.
export fn truss_geometry(segment_count) {
    // Keep the original eight-bay truss as the no-argument default.
    if segment_count == null { segment_count = 8 }

    let length = truss_span(segment_count)
    let half_width = 0.65
    let brace_angle = 0.857072 // atan(1.3 / 1.125): equilateral-triangle bays

    return T {
        // The rail length matches the full braced span. Each outer rail end
        // reaches half a bay beyond the center of the outermost diagonal.
        rail(0.0,  half_width,  half_width, length, 0.13)
        rail(0.0,  half_width, -half_width, length, 0.13)
        rail(0.0, -half_width,  half_width, length, 0.13)
        rail(0.0, -half_width, -half_width, length, 0.13)

        for segment in range(segment_count) {
            let x = (segment - (segment_count - 1) / 2.0) * TRUSS_BAY_WIDTH

            if segment % 2 == 0 {
                // Alternating diagonals on both XY faces (front/back).
                brace_xy(x,  half_width,  brace_angle)
                brace_xy(x, -half_width, -brace_angle)

                // Matching bracing on the XZ faces (top/bottom).
                brace_xz(x,  half_width, -brace_angle)
                brace_xz(x, -half_width,  brace_angle)
            } else {
                brace_xy(x,  half_width, -brace_angle)
                brace_xy(x, -half_width,  brace_angle)

                brace_xz(x,  half_width,  brace_angle)
                brace_xz(x, -half_width, -brace_angle)
            }
        }
    }
}

// Only truss_geometry's four long rails, for a truss seen from afar (its
// short braces dropped).
export fn truss_rails(segment_count) {
    if segment_count == null { segment_count = 8 }
    let length = truss_span(segment_count)
    let half_width = 0.65
    return T {
        rail(0.0,  half_width,  half_width, length, 0.13)
        rail(0.0,  half_width, -half_width, length, 0.13)
        rail(0.0, -half_width,  half_width, length, 0.13)
        rail(0.0, -half_width, -half_width, length, 0.13)
    }
}

// material and texture_uri (both optional) dress the batch: they go inside
// the CombineMesh, where its material and texture are looked for (a Texture
// above the CombineMesh never reaches it), e.g. matcap_metal() with
// "assets/textures/pool/chrome-matcap.png".
export fn truss(segment_count, keep_sources, material, texture_uri) {
    let rails_and_braces = truss_geometry(segment_count)
    if keep_sources {
        return CombineMesh.keep_transforms() {
            name = "truss"
            if material { material }
            if texture_uri { Texture.with_uri(texture_uri) TextureFiltering.linear() }
            rails_and_braces
        }
    }
    return CombineMesh {
        name = "truss"
        if material { material }
        if texture_uri { Texture.with_uri(texture_uri) TextureFiltering.linear() }
        rails_and_braces
    }
}

// Analytic glow along a truss's bars (glow_line halos, the same layout as
// truss()), e.g. for bars the sun catches. faces lists which faces glow:
// "front" (+Z), "back" (-Z), "top" (+Y), "bottom" (-Y); each brings its two
// rails and its braces. Put it beside the truss() it decorates, in the same
// frame, under a glow material (glow_splat.mms gaussian_glow_material): all
// halos under one material are one instanced draw. radius is the glow's
// reach (m) round each bar; color's alpha is its brightness.
export fn truss_glow(segment_count, faces, radius, color) {
    if segment_count == null { segment_count = 8 }
    let length = truss_span(segment_count)
    let half_width = 0.65
    let brace_angle = 0.857072
    let rails = []
    let braces = []
    for face in faces {
        if face == "front" || face == "back" {
            let z = half_width
            if face == "back" { z = -half_width }
            rails.push([half_width, z])
            rails.push([-half_width, z])
            for segment in range(segment_count) {
                let x = (segment - (segment_count - 1) / 2.0) * TRUSS_BAY_WIDTH
                // As truss(): +Z braces lean +angle on even bays, -Z ones the other way.
                let angle = brace_angle
                if (segment % 2 == 0) != (z > 0.0) { angle = -brace_angle }
                braces.push({ x = x y = 0.0 z = z yaw = 0.0 roll = angle })
            }
        }
        if face == "top" || face == "bottom" {
            let y = half_width
            if face == "bottom" { y = -half_width }
            rails.push([y, half_width])
            rails.push([y, -half_width])
            for segment in range(segment_count) {
                let x = (segment - (segment_count - 1) / 2.0) * TRUSS_BAY_WIDTH
                // +Y braces lean -angle on even bays, -Y ones the other way.
                let angle = -brace_angle
                if (segment % 2 == 0) != (y > 0.0) { angle = brace_angle }
                braces.push({ x = x y = y z = 0.0 yaw = angle roll = 0.0 })
            }
        }
    }
    return T {
        name = "truss_glow"
        Raycastable.disabled()
        for rail in rails { T.position(0.0, rail[0], rail[1]) { glow_line(length, radius, color) } }
        for b in braces { T.position(b.x, b.y, b.z).rotation(0.0, b.yaw, b.roll) { glow_line(1.735, radius, color) } }
    }
}

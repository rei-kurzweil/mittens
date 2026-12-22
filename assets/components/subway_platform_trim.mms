// One batch for the floor border, baseboard and cove along every platform
// wall. Each run's local +X points into the platform, +Z along its wall.
// A run with `turn` is an outside corner instead: the floor border and cove
// swept round its (x, z) from yaw through yaw + turn in CORNER_STEPS
// pieces (the baseboards of the runs either side meet at the corner).
export let PLATFORM_BORDER: f32 = 0.10
export let PLATFORM_BORDER_COLOR: vec4 = [0.19, 0.19, 0.20, 1.0]
let BEVEL = 0.03
let OFFSET = 0.001
let CORNER_STEPS = 4

export fn subway_platform_trim(name: str, runs: any, concrete: any) -> any {
    let leg = BEVEL / Math.sqrt(2.0)
    let flat = PLATFORM_BORDER - leg
    let mid = (PLATFORM_BORDER + leg) / 2.0
    fn color() -> any {
        return C.rgba(PLATFORM_BORDER_COLOR[0], PLATFORM_BORDER_COLOR[1], PLATFORM_BORDER_COLOR[2], 1.0)
    }
    fn floor_strip(length: f32) -> any {
        return T.position(mid, OFFSET, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(flat, length, 1.0) {
            R.plane() { color() }
        }
    }
    fn cove(length: f32) -> any {
        return T.position((leg + OFFSET) / 2.0, (leg + OFFSET) / 2.0, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) {
            T.rotation(-Math.pi / 4.0, 0.0, 0.0).scale(length, BEVEL, 1.0) {
                R.plane() { color() }
            }
        }
    }
    return CombineMesh {
        name = name
        concrete.material
        Texture.with_uri(concrete.uri)
        TextureFiltering.linear()
        for run in runs {
            if run["turn"] != null {
                // Each piece's chord at the outer edge of what it covers,
                // so neighbours overlap a little rather than leave slivers.
                let step = run.turn / CORNER_STEPS
                let chord = 2.0 * Math.abs(Math.sin(step / 2.0))
                for k in range(CORNER_STEPS) {
                    T.position(run.x, 0.0, run.z).rotation(0.0, run.yaw + (k + 0.5) * step, 0.0) {
                        floor_strip(chord * PLATFORM_BORDER)
                        cove(chord * leg)
                    }
                }
            } else {
                T.position(run.x, 0.0, run.z).rotation(0.0, run.yaw, 0.0) {
                    floor_strip(run.length)
                    T.position(OFFSET, mid, 0.0).rotation(0.0, Math.pi / 2.0, 0.0).scale(run.length, flat, 1.0) {
                        R.plane() { color() }
                    }
                    cove(run.length)
                }
            }
        }
    }
}

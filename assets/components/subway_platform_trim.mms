// One batch for the floor border, baseboard and cove along every platform
// wall. Each run's local +X points into the platform, +Z along its wall.
export let PLATFORM_BORDER: f32 = 0.10
export let PLATFORM_BORDER_COLOR: vec4 = [0.19, 0.19, 0.20, 1.0]
let BEVEL = 0.03
let OFFSET = 0.001

export fn subway_platform_trim(name: str, runs: any, concrete: any) -> any {
    let leg = BEVEL / Math.sqrt(2.0)
    let flat = PLATFORM_BORDER - leg
    let mid = (PLATFORM_BORDER + leg) / 2.0
    return CombineMesh {
        name = name
        concrete.material
        Texture.with_uri(concrete.uri)
        TextureFiltering.linear()
        for run in runs {
            T.position(run.x, 0.0, run.z).rotation(0.0, run.yaw, 0.0) {
                T.position(mid, OFFSET, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(flat, run.length, 1.0) {
                    R.plane() { C.rgba(PLATFORM_BORDER_COLOR[0], PLATFORM_BORDER_COLOR[1], PLATFORM_BORDER_COLOR[2], 1.0) }
                }
                T.position(OFFSET, mid, 0.0).rotation(0.0, Math.pi / 2.0, 0.0).scale(run.length, flat, 1.0) {
                    R.plane() { C.rgba(PLATFORM_BORDER_COLOR[0], PLATFORM_BORDER_COLOR[1], PLATFORM_BORDER_COLOR[2], 1.0) }
                }
                T.position((leg + OFFSET) / 2.0, (leg + OFFSET) / 2.0, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) {
                    T.rotation(-Math.pi / 4.0, 0.0, 0.0).scale(run.length, BEVEL, 1.0) {
                        R.plane() { C.rgba(PLATFORM_BORDER_COLOR[0], PLATFORM_BORDER_COLOR[1], PLATFORM_BORDER_COLOR[2], 1.0) }
                    }
                }
            }
        }
    }
}

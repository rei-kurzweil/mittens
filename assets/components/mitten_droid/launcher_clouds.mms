import { f32, vec3 } from "types"

let definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/launcher-cloud.frag")
    .inputs({ tint: vec3, falloff: f32 })

// [x, y, z, width] around the edge of the launcher platform. Keep the
// nearest puffs below the floor and let the distant crowns break the horizon.
let BANKS = [
    [-18.0, -2.1, -24.0, 18.0], [1.0, -2.5, -28.0, 21.0], [18.0, -2.1, -25.0, 17.0],
    [-26.0, -2.6, -8.0, 17.0], [26.0, -2.3, -7.0, 17.0],
    [-20.0, -2.8, 14.0, 20.0], [0.0, -2.4, 24.0, 18.0], [21.0, -2.2, 16.0, 19.0],
]
let PUFFS_PER_BANK = 12

fn sample(seed) {
    let value = Math.sin(seed * 12.9898 + 78.233) * 43758.5453
    return value - Math.floor(value)
}

fn bank_cloud(bank, seed) {
    let x = bank[0]
    let y = bank[1]
    let z = bank[2]
    let width = bank[3]
    let yaw = Math.atan2(-x, -z)
    let pitch = -Math.atan2(1.6 - y, Math.sqrt(x * x + z * z))
    return T.position(x, y, z).rotation(pitch, yaw, 0.0) {
        for i in range(PUFFS_PER_BANK) {
            let key = seed + i * 19.37
            let across = (i + sample(key)) / PUFFS_PER_BANK * 2.0 - 1.0
            let arch = Math.sqrt(1.0 - across * across)
            let diameter = width * (0.23 + 0.21 * sample(key + 1.0))
            let top = (sample(key + 2.0) - 0.30) * width * 0.29 * arch
            let depth = (sample(key + 3.0) - 0.5) * width * 0.28
            let shade = 0.93 + 0.07 * sample(key + 4.0)
            T.position(across * width * 0.46, top, depth)
                .scale(diameter * 1.20, diameter, 1.0) {
                R.octagon() { C.rgba(shade, shade, 1.0, 0.84) }
            }
        }
    }
}

// The banks face the platform from their authored positions. One alpha
// material and one mesh are shared by the puffs on the mobile surface path.
export fn launcher_clouds(tint) {
    let material = Material(definition).inputs({ tint = tint falloff = 2.5 })
    let root = T {
        name = "launcher_cloud_banks"
        Raycastable.disabled()
        Selectable.off()
        material
        for index in range(len(BANKS)) {
            bank_cloud(BANKS[index], 32.0 + index * 163.1)
        }
    }
    return { root = root material = material }
}

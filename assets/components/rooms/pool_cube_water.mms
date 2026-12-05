// Pool water reflecting a CubeCamera baked once, instead of the planar
// reflection (an extra view of the hall per eye, every frame). For
// indoor_pool's `water` option:
//
//   indoor_pool(..., { water = pool_cube_water({ size = 256 }) })
//
// Returns the builder indoor_pool calls with the basin, in the pool's own
// frame: { position (the water's middle), width, length, hall_min, hall_max
// (the hall's inside) }. The builder returns { root, material }; the pool
// attaches root and drives material's time_seconds.
//
// The cube bakes once, BAKE_DELAY seconds after the water is built (so the
// hall has reached the GPU). The probe and the hall's box go to the shader in
// world space, read from marker nodes then, so the pool may be placed and
// turned (by quarter turns: the box stays axis-aligned) anywhere.
//
// settings (optional): size (256), probe_height (1.5 m above the water),
// far (300: through the windows to the sky), reflection_strength (0.85).
import { f32, vec3, cube } from "types"

let BAKE_DELAY = 0.5

export fn pool_cube_water(settings) {
    let size = 256
    let probe_height = 1.5
    let far = 300.0
    let reflection_strength = 0.85
    if settings && settings["size"] != null { size = settings.size }
    if settings && settings["probe_height"] != null { probe_height = settings.probe_height }
    if settings && settings["far"] != null { far = settings.far }
    if settings && settings["reflection_strength"] != null { reflection_strength = settings.reflection_strength }

    return fn(basin) {
        let at = basin.position
        let surface = T.position(at[0], at[1], at[2]).rotation_euler(-Math.pi / 2.0, 0.0, 0.0).scale(basin.width, basin.length, 1.0) {
            name = "pool_water_surface_root"
        }
        // Five faces: seen from above, the water never reflects downward.
        let probe = CubeCamera.size(size).faces("+x -x +y +z -z").near(0.05).far(far).exclude(surface)
        let probe_node = T.position(at[0], at[1] + probe_height, at[2]) { name = "pool_water_probe" probe }
        let corner_min = T.position(basin.hall_min[0], basin.hall_min[1], basin.hall_min[2]) { name = "pool_water_box_min" }
        let corner_max = T.position(basin.hall_max[0], basin.hall_max[1], basin.hall_max[2]) { name = "pool_water_box_max" }

        let definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/pool-water-cube.frag").inputs({
            time_seconds: f32, wave_scale: f32, wave_strength: f32,
            reflection_strength: f32, specular_strength: f32, shininess: f32,
            probe_position: vec3, box_min: vec3, box_max: vec3,
            environment: cube
        })
        // Box and probe are placeholders until the bake reads them in world space.
        let material = Material(definition).inputs({
            time_seconds = 0.0 wave_scale = 3.0 wave_strength = 0.025
            reflection_strength = reflection_strength specular_strength = 1.0 shininess = 120.0
            probe_position = [0.0, 0.0, 0.0] box_min = [-1.0, -1.0, -1.0] box_max = [1.0, 1.0, 1.0]
            environment = probe
        })
        // Bound with let before attach (an inline node isn't built until bound).
        let plane = R.plane() {
            name = "pool_water_surface"
            C.rgba(1.0, 1.0, 1.0, 0.28)
            material
        }
        surface.attach(plane)

        let root = T {
            name = "pool_cube_water"
            surface
            probe_node
            corner_min
            corner_max
        }

        let state = { time = 0.0 tick = null }
        state.tick = on(world, "FrameTick", fn(event) {
            state.time = state.time + event.dt_sec
            if state.time < BAKE_DELAY { return }
            let a = corner_min.world_trs().translation
            let b = corner_max.world_trs().translation
            material.set_input("probe_position", probe_node.world_trs().translation)
            material.set_input("box_min", [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.min(a[2], b[2])])
            material.set_input("box_max", [Math.max(a[0], b[0]), Math.max(a[1], b[1]), Math.max(a[2], b[2])])
            probe.bake()
            state.tick.remove()
            state.tick = null
        })
        on(probe, "CaptureReady", fn(event) { print("[pool] water cube baked") })
        return { root = root material = material }
    }
}

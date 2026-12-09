import { gaussian_clouds } from "../assets/components/backgrounds/gaussian_clouds.mms"

XR.off()
BGC.rgba(0.29, 0.53, 0.81, 1.0)

gaussian_clouds([
    [-13.5, 4.5, -22.0, 12.0],
    [-1.5, 5.5, -25.0, 15.0],
    [13.0, 3.8, -31.0, 18.0],
    [-20.0, 14.0, -48.0, 20.0],
    [11.0, 13.0, -49.0, 25.0],
], { light_direction = [-0.55, 0.8, 0.25] ambient = 0.56 })

I.speed(5.0) {
    InputTransformMode.forward_z() { fps_rotation() roll_axis_y() }
    T.position(0.0, 3.0, 9.0) { C3D {} }
}

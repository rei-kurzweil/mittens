import { xr_controller_model } from "../assets/components/xr_controller_model.mms"

// A look at the sketched controller proxies (xr_controller_model.mms): left
// and right, solid, and a faint ghost of each behind.
RendererSettings { window_size(800, 560) }
BGC.rgba(0.93, 0.94, 0.95, 1.0)
T.position(0.0, 0.16, 0.30).rotation(-0.45, 0.0, 0.0) { C3D { fov(40.0) near(0.01) } }
AmbientLight {}
T.rotation(-0.9, 0.4, 0.0) { DirectionalLight {} }

T.position(-0.06, 0.0, 0.0).rotation(0.0, 0.25, 0.0) { xr_controller_model({ hand = "left" name = "left_controller" }) }
T.position(0.06, 0.0, 0.0).rotation(0.0, -0.25, 0.0) { xr_controller_model({ hand = "right" name = "right_controller" }) }
T.position(-0.06, 0.0, -0.18) { xr_controller_model({ hand = "left" opacity = 0.35 name = "left_ghost" }) }
T.position(0.06, 0.0, -0.18) { xr_controller_model({ hand = "right" opacity = 0.35 name = "right_ghost" }) }

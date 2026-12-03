import { anime_surface } from "../materials/anime_surface.mms"

// A viewing scope on a post: put your head to its eyepiece and you see live
// through the selected surveillance camera (its CameraXR becomes the active
// headset camera); the sticks pan and tilt that camera. Pull your head back
// out (more than EXIT_DISTANCE from where it went in) or press grip to come
// back to your own view (B also works). While you look through, either
// trigger fires the camera's gun (its shots show in the view), and the
// camera's own tracking and scanning pause. Under the eyepiece, a row of radio keys picks the
// camera and a toggle key turns the third-person view on and off.
//
// The origin is on the floor under the post; the eyepiece faces +Z (stand
// on that side).
//
// cameras: surveillance_camera results ({ view, turn, label, fire_start,
// fire_end }).
// options:
//   name; head (the player's head transform); player_view (the player's
//   CameraXR, made active again on the way out); rider (the player's Rider:
//   walking is off while looking through); camera_view ({ enabled(), set(on) },
//   for the third-person toggle; optional), control (optional: a shared
//   control state, told which camera you steer and its aim), on_view(index)
//   (optional: the camera you start looking through, then -1 when you stop)
// Returns { root, viewing(), dispose() } (dispose before removing it).
let EYE_HEIGHT = 1.55
let ENTER_DISTANCE = 0.16
let EXIT_DISTANCE = 0.3
// Radians per second at full stick.
let TURN_RATE = 1.2

export fn camera_scope(cameras, options) {
    let name = "camera_scope"
    if options["name"] != null { name = options.name }
    let material = anime_surface()
    let state = {
        selected = 0 viewing = false armed = true entry = null
        stick = [0.0, 0.0] elapsed = 0.0 locomotion = true
    }
    let eyepiece = T.position(0.0, EYE_HEIGHT, 0.1) { name = name + "_eyepiece" }
    let root = T {
        name = name
        CombineMesh {
            material
            T.position(0.0, 0.6, 0.0).scale(0.08, 1.2, 0.08) { R.cube() { C.rgba(0.5, 0.51, 0.53, 1.0) } }
            T.position(0.0, 0.01, 0.0).scale(0.4, 0.02, 0.4) { R.cube() { C.rgba(0.3, 0.31, 0.33, 1.0) } }
            T.position(0.0, EYE_HEIGHT, -0.08).scale(0.3, 0.2, 0.34) { R.cube() { C.rgba(0.18, 0.19, 0.22, 1.0) } }
            T.position(0.0, EYE_HEIGHT, 0.09).scale(0.2, 0.08, 0.04) { R.cube() { C.rgba(0.06, 0.06, 0.07, 1.0) } }
        }
        eyepiece
    }

    // The keys: one per camera, then the third-person toggle.
    let keys = []
    let captions = []
    let count = len(cameras)
    fn key_spot(i) { return [(i - count / 2.0) * 0.16, 1.2, 0.12] }
    fn add_key(i, text) {
        let caption = Text { text C.rgba(0.12, 0.13, 0.16, 1.0) }
        let spot = key_spot(i)
        let key = T.position(spot[0], spot[1], spot[2]) {
            name = name + "_key_" + i
            T.scale(0.14, 0.08, 0.03) {
                R.cube() { material C.rgba(0.86, 0.87, 0.89, 1.0) Raycastable.click_only() { interaction_priority(180) } }
            }
            T.position(-0.06, -0.01, 0.017).scale(0.018, 0.018, 0.018) { Raycastable.disabled() caption }
        }
        root.attach(key)
        keys.push(key)
        captions.push(caption)
        return key
    }
    fn refresh() {
        for i in range(count) {
            let mark = "  "
            if i == state.selected { mark = "# " }
            captions[i].set_text(mark + cameras[i].label)
        }
        if options["camera_view"] {
            let mark = "  "
            if options.camera_view.enabled() { mark = "# " }
            captions[count].set_text(mark + "3rd person")
        }
    }
    fn radio(i) {
        let key = add_key(i, cameras[i].label)
        on(key, "Click", fn(event) {
            if state.viewing { return }
            state.selected = i
            refresh()
        })
    }
    for i in range(count) { radio(i) }
    if options["camera_view"] {
        let toggle = add_key(count, "3rd person")
        on(toggle, "Click", fn(event) {
            options.camera_view.set(!options.camera_view.enabled())
            refresh()
        })
    }
    refresh()

    fn enter() {
        let camera = cameras[state.selected]
        state.viewing = true
        state.armed = false
        state.entry = options.head.world_trs().translation
        camera.set_manual(true)
        if options["control"] {
            let angles = camera.angles()
            options.control.steer(state.selected, true, angles.yaw, angles.pitch)
        }
        camera.view.set_enabled(true)
        camera.view.make_active_camera()
        if options["on_view"] { options.on_view(state.selected) }
        print("[camera_scope] looking through " + camera.label)
        if options["rider"] {
            state.locomotion = options.rider.locomotion_enabled()
            options.rider.set_locomotion_enabled(false)
        }
    }
    fn leave() {
        if !state.viewing { return }
        state.viewing = false
        cameras[state.selected].fire_end()
        options.player_view.make_active_camera()
        cameras[state.selected].view.set_enabled(false)
        cameras[state.selected].set_manual(false)
        if options["control"] {
            let angles = cameras[state.selected].angles()
            options.control.steer(state.selected, false, angles.yaw, angles.pitch)
        }
        if options["on_view"] { options.on_view(-1) }
        print("[camera_scope] back to your own view")
        if options["rider"] { options.rider.set_locomotion_enabled(state.locomotion) }
    }
    fn distance(a, b) {
        let dx = a[0] - b[0]
        let dy = a[1] - b[1]
        let dz = a[2] - b[2]
        return Math.sqrt(dx * dx + dy * dy + dz * dz)
    }
    let bindings = []
    bindings.push(on_global("XrAxisChanged", fn(event) {
        if !state.viewing { return }
        if event.control == "LeftStick" || event.control == "RightStick" { state.stick = event.value }
        // A grip squeezed most of the way also leaves (as its button).
        if (event.control == "LeftGrip" || event.control == "RightGrip") && event.value[0] > 0.7 { leave() }
    }))
    bindings.push(on_global("XrButtonDown", fn(event) {
        if event.control == "LeftGrip" || event.control == "RightGrip" || event.control == "ButtonB" { leave() }
        if state.viewing && (event.control == "LeftTrigger" || event.control == "RightTrigger") {
            cameras[state.selected].fire_start()
        }
    }))
    bindings.push(on_global("XrButtonUp", fn(event) {
        if state.viewing && (event.control == "LeftTrigger" || event.control == "RightTrigger") {
            cameras[state.selected].fire_end()
        }
    }))
    bindings.push(on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        if state.viewing {
            let x = state.stick[0]
            let y = state.stick[1]
            if Math.abs(x) > 0.15 || Math.abs(y) > 0.15 {
                cameras[state.selected].turn(-x * TURN_RATE * dt, y * TURN_RATE * dt)
                if options["control"] {
                    let angles = cameras[state.selected].angles()
                    options.control.steer(state.selected, true, angles.yaw, angles.pitch)
                }
            }
        }
        state.elapsed = state.elapsed + dt
        if state.elapsed < 0.1 { return }
        state.elapsed = 0.0
        let head = options.head.world_trs().translation
        if state.viewing {
            if distance(head, state.entry) > EXIT_DISTANCE { leave() }
            return
        }
        let near = distance(head, eyepiece.world_trs().translation)
        // After leaving, the head has to come away before it can go in again.
        if near > EXIT_DISTANCE { state.armed = true }
        if state.armed && near < ENTER_DISTANCE && count > 0 { enter() }
    }))
    // Before removing the scope: hand the view back and stop listening.
    fn dispose() {
        leave()
        for binding in bindings { binding.remove() }
    }
    return { root = root viewing = fn() { return state.viewing } dispose = dispose }
}

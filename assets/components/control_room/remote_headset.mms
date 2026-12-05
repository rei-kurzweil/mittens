import { anime_surface } from "../materials/anime_surface.mms"
import { xr_controller_model } from "../xr_controller_model.mms"

// A VR headset in the game: put it on (drop it on your head's equipment
// slot) and you are in the selected unit, a surveillance camera or a
// drone, seeing through its camera; take it off (grab it from your head),
// or press B or Y, to come back to your own eyes. A re-enters while you still
// wear it. A unit that reports itself gone (alive() false) sends you back.
// Inside a unit: the right stick aims its camera, the left stick drives it
// (a drone, with drive) or aims too (a fixed camera), and either trigger
// fires its gun; your controllers show in the view where your hands are
// (there is no avatar there to have hands), and walking is off.
//
// The headset rests on a stand with a row of keys to pick the unit (before
// putting it on), and a View key beside them that puts you in the selected
// unit without wearing it (B, Y or either grip to come back; a hint in the
// view says so). The way back takes effect on the next frame, so the press
// that brings you back can't also reach the scene's own B / Y handlers
// (they see viewing() still true and skip it). The keys'
// labels glow so they read in a dark room. The origin is on the floor under
// the stand; the keys face +Z.
//
// units: [{ label, camera (a surveillance_camera result: view, eye, turn,
// angles, fire_start, fire_end, set_manual), index (optional: the camera's
// index in the shared control state, which is told while you steer it),
// drive(input) (optional: a drone's set_control_input), alive() (optional)
// }]; more with add_unit.
// options: name; head (the player's head transform), or head_target() (a
// function returning it: a rig's head changes when its avatar does); left, right (the
// player's controller transforms, for the controllers shown in the view);
// player_view (the player's CameraXR, made active again on the way out);
// rider (the player's Rider: walking is off inside a unit); control
// (optional: a shared control state, told which camera you steer and its
// aim, by index); on_view(index) (optional: the unit you're in, then -1).
// Returns { root, headset, wearing(), viewing(), add_unit(unit), dispose() }.
let STAND_HEIGHT = 1.0
// Radians per second at full stick.
let TURN_RATE = 1.2
let DEAD_ZONE = 0.15
// The keys: dark, with glowing labels, one every KEY_STEP down the stand.
let KEY = [0.16, 0.17, 0.20]
let KEY_TEXT = [0.95, 0.93, 0.85]
let KEY_STEP = 0.12

export fn remote_headset(units, options) {
    let name = "remote_headset"
    if options["name"] != null { name = options.name }
    let material = anime_surface()
    let state = {
        selected = 0 viewing = false worn = false locomotion = true
        right = [0.0, 0.0] left = [0.0, 0.0] firing = false leave_requested = false
    }

    // The headset: a visor with a strap, grabbable, worn on the head slot
    // (sitting on top of the head). Separate boxes, each raycastable, so a
    // pointer can grab it (three draws).
    let headset = T.position(0.0, STAND_HEIGHT + 0.06, 0.0) {
        name = name + "_headset"
        T.scale(0.19, 0.09, 0.10) { R.cube() { material C.rgba(0.12, 0.13, 0.15, 1.0) Raycastable.enabled() } }
        T.position(0.0, 0.0, -0.052).scale(0.17, 0.06, 0.006) { R.cube() { material C.rgba(0.20, 0.55, 0.85, 1.0) EM.on().intensity(0.6) Raycastable.enabled() } }
        T.position(0.0, 0.03, 0.08).scale(0.17, 0.02, 0.10) { R.cube() { material C.rgba(0.25, 0.26, 0.28, 1.0) Raycastable.enabled() } }
        Grabbable {}
    }
    headset.equipment_kind = "headset"
    headset.align_to_equipment_slot = true

    let root = T {
        name = name
        CombineMesh {
            material
            T.position(0.0, STAND_HEIGHT / 2.0, 0.0).scale(0.08, STAND_HEIGHT, 0.08) { R.cube() { C.rgba(0.5, 0.51, 0.53, 1.0) } }
            T.position(0.0, 0.01, 0.0).scale(0.4, 0.02, 0.4) { R.cube() { C.rgba(0.3, 0.31, 0.33, 1.0) } }
            T.position(0.0, STAND_HEIGHT, 0.0).scale(0.3, 0.02, 0.22) { R.cube() { C.rgba(0.3, 0.31, 0.33, 1.0) } }
        }
        headset
    }

    // The keys: one per unit, picking which the headset puts you in.
    let captions = []
    let keys = []
    fn refresh() {
        for i in range(len(captions)) {
            let mark = "  "
            if i == state.selected { mark = "# " }
            captions[i].set_text(mark + units[i].label)
        }
    }
    fn add_key(i) {
        let label = units[i].label
        let caption = Text { label C.rgba(KEY_TEXT[0], KEY_TEXT[1], KEY_TEXT[2], 1.0) EM.on() }
        let key = T.position(0.0, STAND_HEIGHT - 0.12 - i * KEY_STEP, 0.06) {
            name = name + "_key_" + i
            T.scale(0.36, 0.10, 0.03) {
                R.cube() { material C.rgba(KEY[0], KEY[1], KEY[2], 1.0) Raycastable.click_only() { interaction_priority(180) } }
            }
            T.position(-0.165, -0.014, 0.017).scale(0.028, 0.028, 0.028) { Raycastable.disabled() caption }
        }
        root.attach(key)
        keys.push(key)
        captions.push(caption)
        on(key, "Click", fn(event) {
            if state.viewing { return }
            state.selected = i
            refresh()
        })
    }
    for i in range(len(units)) { add_key(i) }
    refresh()

    // Your controllers, shown in the unit's view where your hands are
    // relative to your head; parked (hidden) otherwise.
    // Bound with let: a component built inline in a table stays unbuilt.
    let left_model = T { Raycastable.disabled() xr_controller_model({ hand = "left" name = name + "_left_controller" }) }
    let right_model = T { Raycastable.disabled() xr_controller_model({ hand = "right" name = name + "_right_controller" }) }
    let shown = { left = left_model right = right_model }
    // Shown in the view, low in front: how to come back.
    let back_hint = T.position(-0.11, -0.16, -0.5).scale(0.012, 0.012, 0.012) {
        Raycastable.disabled()
        Text { "B, Y or grip: back to your own eyes" C.rgba(KEY_TEXT[0], KEY_TEXT[1], KEY_TEXT[2], 1.0) EM.on() }
    }
    let parking = T { name = name + "_controllers_parked" left_model right_model back_hint }
    root.attach(parking)
    parking.set_rendered(false)

    fn conj(q) { return [-q[0], -q[1], -q[2], q[3]] }
    fn qmul(a, b) {
        return [
            a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
            a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
            a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
            a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
        ]
    }
    fn rotate(q, v) {
        let r = qmul(qmul(q, [v[0], v[1], v[2], 0.0]), conj(q))
        return [r[0], r[1], r[2]]
    }
    // A hand's pose relative to the head, placed the same in the view.
    fn place_controller(model, hand, head) {
        if !hand { return }
        let h = hand.world_trs()
        let inverse = conj(head.rotation_quat_xyzw)
        let d = [h.translation[0] - head.translation[0], h.translation[1] - head.translation[1], h.translation[2] - head.translation[2]]
        model.trs({ translation = rotate(inverse, d) rotation_quat_xyzw = qmul(inverse, h.rotation_quat_xyzw) scale = [1.0, 1.0, 1.0] })
    }

    fn unit() { return units[state.selected] }
    fn steer_report() {
        if options["control"] && unit()["index"] != null {
            let angles = unit().camera.angles()
            options.control.steer(unit().index, true, angles.yaw, angles.pitch)
        }
    }
    fn enter() {
        if state.viewing || len(units) == 0 { return }
        state.leave_requested = false
        let camera = unit().camera
        state.viewing = true
        camera.set_manual(true)
        steer_report()
        camera.view.set_enabled(true)
        camera.view.make_active_camera()
        camera.eye.attach(shown.left)
        camera.eye.attach(shown.right)
        camera.eye.attach(back_hint)
        if options["on_view"] { options.on_view(state.selected) }
        print("[remote_headset] in " + unit().label)
        if options["rider"] {
            state.locomotion = options.rider.locomotion_enabled()
            options.rider.set_locomotion_enabled(false)
        }
    }
    fn leave() {
        state.leave_requested = false
        if !state.viewing { return }
        state.viewing = false
        let camera = unit().camera
        if state.firing { camera.fire_end() }
        state.firing = false
        if unit()["drive"] { unit().drive({ throttle = 0.0 steering = 0.0 brake = true }) }
        options.player_view.make_active_camera()
        camera.view.set_enabled(false)
        camera.set_manual(false)
        parking.attach(shown.left)
        parking.attach(shown.right)
        parking.attach(back_hint)
        if options["control"] && unit()["index"] != null {
            let angles = camera.angles()
            options.control.steer(unit().index, false, angles.yaw, angles.pitch)
        }
        if options["on_view"] { options.on_view(-1) }
        print("[remote_headset] back to your own eyes")
        if options["rider"] { options.rider.set_locomotion_enabled(state.locomotion) }
    }

    // Worn on your own head (not someone else's): in; taken off: out.
    fn head() {
        if options["head_target"] { return options.head_target() }
        return options.head
    }
    fn own_head() {
        let a = headset.world_trs().translation
        let b = head().world_trs().translation
        let dx = a[0] - b[0] let dy = a[1] - b[1] let dz = a[2] - b[2]
        return Math.sqrt(dx * dx + dy * dy + dz * dz) < 0.6
    }
    // The View key: in without wearing the headset, out again.
    let view_caption = Text { "View" C.rgba(0.55, 1.0, 0.65, 1.0) EM.on() }
    let view_key = T.position(0.30, STAND_HEIGHT - 0.12, 0.06) {
        name = name + "_view_key"
        T.scale(0.20, 0.10, 0.03) {
            R.cube() { material C.rgba(0.10, 0.24, 0.16, 1.0) Raycastable.click_only() { interaction_priority(180) } }
        }
        T.position(-0.06, -0.014, 0.017).scale(0.028, 0.028, 0.028) { Raycastable.disabled() view_caption }
    }
    root.attach(view_key)
    let hint = Text { "Wear the headset or press View. B, Y or grip: back" C.rgba(KEY_TEXT[0], KEY_TEXT[1], KEY_TEXT[2], 1.0) EM.on() }
    let hint_spot = T.position(-0.18, STAND_HEIGHT + 0.22, 0.0).scale(0.02, 0.02, 0.02) { Raycastable.disabled() hint }
    root.attach(hint_spot)
    let bindings = []
    bindings.push(on(view_key, "Click", fn(event) {
        if state.viewing { leave() } else { enter() }
    }))
    bindings.push(on(headset, "DataEvent", fn(event) {
        if event == "EquipmentAdded:equipment_head" && own_head() {
            state.worn = true
            enter()
        }
        if event == "EquipmentRemoved:equipment_head" && state.worn {
            state.worn = false
            leave()
        }
    }))
    bindings.push(on_global("XrAxisChanged", fn(event) {
        if !state.viewing { return }
        if event.control == "RightStick" { state.right = event.value }
        if event.control == "LeftStick" { state.left = event.value }
    }))
    bindings.push(on_global("XrButtonDown", fn(event) {
        let back_button = event.control == "ButtonB" || event.control == "ButtonY"
        if state.viewing && (back_button || event.control == "LeftGrip" || event.control == "RightGrip") {
            // Worn, the way back is taking it off (or B / Y): a grip may be
            // reaching for it. Next frame (the tick), not now.
            if !state.worn || back_button { state.leave_requested = true }
        }
        if event.control == "ButtonA" && state.worn { enter() }
        if state.viewing && (event.control == "LeftTrigger" || event.control == "RightTrigger") && !state.firing {
            state.firing = true
            print("[remote_headset] firing " + unit().label)
            unit().camera.fire_start()
        }
    }))
    bindings.push(on_global("XrButtonUp", fn(event) {
        if state.viewing && (event.control == "LeftTrigger" || event.control == "RightTrigger") && state.firing {
            state.firing = false
            unit().camera.fire_end()
        }
    }))
    // Each frame only while inside a unit (bypassed otherwise).
    let tick = on(world, "FrameTick", fn(event) {
        if !state.viewing { return }
        if state.leave_requested {
            leave()
            return
        }
        let dt = event.dt_sec
        let current = unit()
        if current["alive"] && !current.alive() {
            leave()
            return
        }
        let aim = state.right
        if current["drive"] {
            let throttle = 0.0 let steering = 0.0
            if Math.abs(state.left[1]) > DEAD_ZONE { throttle = state.left[1] }
            if Math.abs(state.left[0]) > DEAD_ZONE { steering = state.left[0] }
            current.drive({ throttle = throttle steering = steering brake = false })
        } else if Math.abs(state.left[0]) + Math.abs(state.left[1]) > Math.abs(aim[0]) + Math.abs(aim[1]) {
            aim = state.left
        }
        if Math.abs(aim[0]) > DEAD_ZONE || Math.abs(aim[1]) > DEAD_ZONE {
            current.camera.turn(-aim[0] * TURN_RATE * dt, aim[1] * TURN_RATE * dt)
            steer_report()
        }
        let pose = head().world_trs()
        place_controller(shown.left, options["left"], pose)
        place_controller(shown.right, options["right"], pose)
    })
    bindings.push(tick)

    fn add_unit(next) {
        units.push(next)
        add_key(len(units) - 1)
        refresh()
    }
    fn dispose() {
        leave()
        for binding in bindings { binding.remove() }
    }
    return {
        root = root headset = headset add_unit = add_unit dispose = dispose
        wearing = fn() { return state.worn } viewing = fn() { return state.viewing }
    }
}

import { anime_surface } from "../materials/anime_surface.mms"
import { xr_controller_model } from "../xr_controller_model.mms"
import { drone_hud } from "./drone_hud.mms"

// A wired VR headset in the game (docs/task/security-room-wired-headset.md).
// It hangs on a wall hook beside a sign; its cord ends in a plug. Plug it
// into the mini PC under a monitor (socket(m), placed by the room at each
// PC's top port), put the headset on (drop it on your head's equipment slot) and you are in
// whatever that monitor shows: a surveillance camera or a drone, seeing
// through its camera. Come back with B or Y, by taking the headset off, or
// by pulling the plug; A goes back in while you wear it, plugged in. If the
// monitor switches feeds while you're in it, you go with it. A unit that
// reports itself gone (alive() false) sends you back.
// Inside a unit: the right stick aims its camera, the left stick drives it
// (a drone, with drive) or aims too (a fixed camera), and either trigger
// fires its gun; your controllers show in the view where your hands are
// (there is no avatar there to have hands), and walking is off. A drone's
// view also shows drive controls (drone_hud.mms): a stick low on the right
// to grab with grip and drag, and a fire button low on the left to touch.
//
// The cord is a straight segment from the battery pack to the plug for now
// (no secondary motion yet; it gets rope physics later).
//
// The origin is on the wall at floor level; +Z faces into the room.
//
// options: name; unit_for(m) (the unit monitor m shows: { label, camera (a
// surveillance_camera result: view, eye, turn, angles, fire_start,
// fire_end, set_manual), feed_index, index (optional: the camera's index in
// the shared control state, which is told while you steer it), drive(input)
// (optional: a drone's set_control_input), alive() (optional) }, or null);
// head (the player's head transform), or head_target() (a function
// returning it: a rig's head changes when its avatar does); left, right (the
// player's controller transforms, for the controllers shown in the view);
// player_view (the player's CameraXR, made active again on the way out);
// camera_view (optional: { enabled() }, the player's third-person view: on,
// head tracking moves the view about the lens; off, it stays at the lens);
// rider (the player's Rider: walking is off inside a unit); control
// (optional: a shared control state, told which camera you steer and its
// aim, by index); on_view(feed_index) (optional: the feed you're in, then
// -1).
// Returns { root, headset, plug, socket(m), feed_changed(m), wearing(),
// viewing(), dispose() }.
// Radians per second at full stick.
let TURN_RATE = 1.2
let DEAD_ZONE = 0.15
let TEXT = [0.95, 0.93, 0.85]
// The head's middle, behind the visor's (the straps go round it).
let HEAD_BACK = 0.12
let CORD_RADIUS = 0.004
let HOOK_HEIGHT = 1.5

export fn remote_headset(options) {
    let name = "remote_headset"
    if options["name"] != null { name = options.name }
    let material = anime_surface()
    let state = {
        viewing = false worn = false locomotion = true monitor = -1 unit = null
        right = [0.0, 0.0] left = [0.0, 0.0] firing = false triggers = false hud_firing = false leave_requested = false
        cord_a = [0.0, 0.0, 0.0] cord_b = [0.0, 0.0, 0.0]
    }

    // The headset, its visor facing -Z: visor and lens; side straps round
    // the head and a strap over the top; a curved battery pack at the back
    // (a section of a torus) with a cushion inside it, and one on the face.
    // The visor is the grab surface; straps and cushions are one combined
    // mesh each (four draws in all).
    let strap = [0.18, 0.19, 0.21]
    let cushion = [0.55, 0.52, 0.50]
    let back = Math.pi / 2.0
    let cord_start = T.position(0.0, -0.035, HEAD_BACK + 0.13) { name = name + "_cord_start" }
    let headset = T {
        name = name + "_headset"
        T.scale(0.19, 0.09, 0.10) { R.cube() { material C.rgba(0.12, 0.13, 0.15, 1.0) Raycastable.enabled() } }
        T.position(0.0, 0.0, -0.052).scale(0.17, 0.06, 0.006) { R.cube() { material C.rgba(0.20, 0.55, 0.85, 1.0) EM.on().intensity(0.6) Raycastable.disabled() } }
        CombineMesh {
            name = name + "_straps"
            material
            // Round the head from one side of the visor to the other.
            T.position(0.0, 0.0, HEAD_BACK).scale(1.0, 2.5, 1.0) { R.partial_torus(0.10, 0.008, -0.37, 3.88, 24, 4) { C.rgba(strap[0], strap[1], strap[2], 1.0) } }
            // Over the top, from the visor's top to the battery pack.
            T.position(0.0, 0.0, HEAD_BACK).rotation(0.0, 0.0, Math.pi / 2.0).scale(1.0, 2.5, 1.0) { R.partial_torus(0.10, 0.008, -1.25, 2.5, 16, 4) { C.rgba(strap[0], strap[1], strap[2], 1.0) } }
            // The battery pack round the back of the head.
            T.position(0.0, 0.0, HEAD_BACK).scale(1.0, 1.4, 1.0) { R.partial_torus(0.118, 0.03, back - 0.8, 1.6, 12, 4) { C.rgba(strap[0], strap[1], strap[2], 1.0) } }
        }
        CombineMesh {
            name = name + "_cushions"
            material
            T.position(0.0, 0.0, 0.058).scale(0.17, 0.07, 0.016) { R.cube() { C.rgba(cushion[0], cushion[1], cushion[2], 1.0) } }
            T.position(0.0, 0.0, HEAD_BACK).scale(1.0, 4.0, 1.0) { R.partial_torus(0.084, 0.008, back - 0.75, 1.5, 12, 8) { C.rgba(cushion[0], cushion[1], cushion[2], 1.0) } }
        }
        Grabbable {}
    }
    headset.attach(cord_start)
    headset.equipment_kind = "headset"
    headset.align_to_equipment_slot = true
    headset.is_remote_headset = true

    // The plug: a flat grabbable connector, its contacts toward -Z.
    let cord_end = T.position(0.0, 0.0, 0.025) { name = name + "_cord_end" }
    let plug = T.position(0.22, HOOK_HEIGHT - 0.35, 0.08).rotation(-Math.pi / 2.0, 0.0, 0.0) {
        name = name + "_plug"
        T.scale(0.026, 0.012, 0.05) { R.cube() { material C.rgba(0.10, 0.10, 0.11, 1.0) Raycastable.enabled() } }
        T.position(0.0, 0.0, -0.032).scale(0.018, 0.006, 0.014) { R.cube() { material C.rgba(0.75, 0.72, 0.55, 1.0) Raycastable.disabled() } }
        Grabbable {}
    }
    plug.attach(cord_end)
    plug.is_headset_plug = true

    // The cord: a unit cylinder (along +Y from its base) stretched from the
    // battery pack to the plug.
    let cord = T {
        name = name + "_cord"
        R.cylinder(1.0, 1.0, 6) { material C.rgba(0.08, 0.08, 0.09, 1.0) Raycastable.disabled() }
    }

    // The hook: the headset hangs from it, turned to face the room; let go
    // of the headset near it to hang it back.
    let hook_zone = Zone.sphere(0.25).receive_drops(0) { name = name + "_hook" }
    let hang = T.position(0.0, HOOK_HEIGHT - 0.08, 0.14).rotation(0.0, Math.pi, 0.0) { hook_zone }
    fn hang_up() {
        hook_zone.attach(headset)
        headset.trs({ translation = [0.0, 0.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
    }

    // The sign beside the hook, and a line saying where the plug is.
    let status = Text { "Not plugged in" C.rgba(0.55, 1.0, 0.65, 1.0) EM.on() }
    fn sign_line(text, row, color) {
        return T.position(-0.20, 0.17 - row * 0.065, 0.012).scale(0.028, 0.028, 0.028) {
            Raycastable.disabled()
            Text { text C.rgba(color[0], color[1], color[2], 1.0) EM.on() }
        }
    }
    let sign = T.position(0.55, HOOK_HEIGHT - 0.05, 0.0) {
        name = name + "_sign"
        T.scale(0.5, 0.48, 0.02) { R.cube() { material C.rgba(0.10, 0.11, 0.13, 1.0) Raycastable.disabled() } }
        sign_line("VR HEADSET", 0, [0.70, 0.90, 1.0])
        sign_line("1. Pick up the headset", 1, TEXT)
        sign_line("2. Grab the cord's plug", 2, TEXT)
        sign_line("3. Plug it into a monitor's PC", 3, TEXT)
        sign_line("4. Put the headset on", 4, TEXT)
        sign_line("B or Y: back to your own eyes", 5, TEXT)
        T.position(-0.20, 0.17 - 6 * 0.065, 0.012).scale(0.028, 0.028, 0.028) { Raycastable.disabled() status }
    }

    let root = T {
        name = name
        // The hook: a short bar out of the wall.
        T.position(0.0, HOOK_HEIGHT, 0.05).scale(0.02, 0.02, 0.10) { R.cube() { material C.rgba(0.5, 0.51, 0.53, 1.0) Raycastable.disabled() } }
        hang
        sign
        plug
        cord
    }
    hang_up()

    // Your controllers, shown in the unit's view where your hands are
    // relative to your head; parked (hidden) otherwise.
    // Bound with let: a component built inline in a table stays unbuilt.
    let left_model = T { Raycastable.disabled() xr_controller_model({ hand = "left" name = name + "_left_controller" }) }
    let right_model = T { Raycastable.disabled() xr_controller_model({ hand = "right" name = name + "_right_controller" }) }
    let shown = { left = left_model right = right_model }
    // Shown in the view, low in front: how to come back.
    let back_hint = T.position(-0.11, -0.16, -0.5).scale(0.012, 0.012, 0.012) {
        Raycastable.disabled()
        Text { "B or Y: back to your own eyes" C.rgba(TEXT[0], TEXT[1], TEXT[2], 1.0) EM.on() }
    }
    // Fire from a trigger or the HUD's button: the gun fires while either holds.
    fn sync_fire() {
        let want = state.viewing && (state.triggers || state.hud_firing)
        if want == state.firing { return }
        state.firing = want
        if want {
            print("[remote_headset] firing " + state.unit.label)
            state.unit.camera.fire_start()
        } else {
            state.unit.camera.fire_end()
        }
    }
    let hud = drone_hud({ name = name + "_drone_hud" on_fire = fn(on) {
        state.hud_firing = on
        sync_fire()
    } })
    let parking = T { name = name + "_controllers_parked" left_model right_model back_hint hud.root }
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
    // A hand's position relative to the head (null without the hand).
    fn head_local(hand, head) {
        if !hand { return null }
        let t = hand.world_trs().translation
        return rotate(conj(head.rotation_quat_xyzw), [t[0] - head.translation[0], t[1] - head.translation[1], t[2] - head.translation[2]])
    }
    // A hand's pose relative to the head, placed the same in the view.
    fn place_controller(model, hand, head) {
        if !hand { return }
        let h = hand.world_trs()
        let inverse = conj(head.rotation_quat_xyzw)
        let d = [h.translation[0] - head.translation[0], h.translation[1] - head.translation[1], h.translation[2] - head.translation[2]]
        model.trs({ translation = rotate(inverse, d) rotation_quat_xyzw = qmul(inverse, h.rotation_quat_xyzw) scale = [1.0, 1.0, 1.0] })
    }

    // The cord from the battery pack to the plug, rebuilt only when either
    // end has moved.
    fn moved(a, b) {
        return Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]) > 0.001
    }
    fn update_cord() {
        let a = cord_start.world_trs().translation
        let b = cord_end.world_trs().translation
        if !moved(a, state.cord_a) && !moved(b, state.cord_b) { return }
        state.cord_a = a
        state.cord_b = b
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
        let length = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        if length < 0.0001 { return }
        let u = [d[0] / length, d[1] / length, d[2] / length]
        // The shortest turn from +Y to u.
        let q = [1.0, 0.0, 0.0, 0.0]
        if u[1] > -0.9999 {
            let w = 1.0 + u[1]
            let n = Math.sqrt(u[2] * u[2] + u[0] * u[0] + w * w)
            q = [u[2] / n, 0.0, -u[0] / n, w / n]
        }
        cord.world_trs({ translation = a rotation_quat_xyzw = q scale = [CORD_RADIUS, length, CORD_RADIUS] })
    }

    fn steer_report() {
        let unit = state.unit
        if options["control"] && unit && unit["index"] != null {
            let angles = unit.camera.angles()
            options.control.steer(unit.index, true, angles.yaw, angles.pitch)
        }
    }
    fn enter() {
        if state.viewing || state.monitor < 0 { return }
        let unit = options.unit_for(state.monitor)
        if !unit { return }
        state.unit = unit
        state.leave_requested = false
        let camera = unit.camera
        state.viewing = true
        camera.set_manual(true)
        steer_report()
        // First person, the view stays at the lens whatever your head does;
        // with your third-person view on, head tracking moves it from there.
        let lens = "locked"
        if options["camera_view"] && options.camera_view.enabled() { lens = "centered" }
        camera.view.set_lens(lens)
        camera.view.set_enabled(true)
        camera.view.make_active_camera()
        camera.eye.attach(shown.left)
        camera.eye.attach(shown.right)
        camera.eye.attach(back_hint)
        if unit["drive"] { camera.eye.attach(hud.root) }
        if options["on_view"] { options.on_view(unit.feed_index) }
        print("[remote_headset] in " + unit.label)
        if options["rider"] {
            state.locomotion = options.rider.locomotion_enabled()
            options.rider.set_locomotion_enabled(false)
        }
    }
    fn leave() {
        state.leave_requested = false
        if !state.viewing { return }
        state.viewing = false
        let unit = state.unit
        let camera = unit.camera
        state.triggers = false
        hud.reset()
        if state.firing { camera.fire_end() }
        state.firing = false
        if unit["drive"] { unit.drive({ throttle = 0.0 steering = 0.0 brake = true }) }
        options.player_view.make_active_camera()
        camera.view.set_enabled(false)
        camera.set_manual(false)
        parking.attach(shown.left)
        parking.attach(shown.right)
        parking.attach(back_hint)
        parking.attach(hud.root)
        if options["control"] && unit["index"] != null {
            let angles = camera.angles()
            options.control.steer(unit.index, false, angles.yaw, angles.pitch)
        }
        if options["on_view"] { options.on_view(-1) }
        print("[remote_headset] back to your own eyes")
        if options["rider"] { options.rider.set_locomotion_enabled(state.locomotion) }
    }

    fn show_status() {
        if state.monitor < 0 {
            status.set_text("Not plugged in")
            return
        }
        let unit = options.unit_for(state.monitor)
        let text = "Plugged into monitor " + (state.monitor + 1)
        if unit { text = text + ": " + unit.label }
        status.set_text(text)
    }
    fn plug_in(m) {
        state.monitor = m
        show_status()
        print("[remote_headset] plugged into monitor " + (m + 1))
        if state.worn { enter() }
    }
    fn unplug() {
        if state.monitor < 0 { return }
        state.monitor = -1
        show_status()
        leave()
    }

    // Monitor m's socket, placed at its PC's port (which faces +Z): let go
    // of the plug near it and it goes in, flush with the PC's front.
    fn socket(m) {
        let zone = Zone.sphere(0.12).receive_drops(0) { name = name + "_socket_" + m }
        on(zone, "ZoneDropped", fn(drop) {
            if drop.target.is_headset_plug != true { return }
            zone.attach(drop.target)
            drop.target.trs({ translation = [0.0, 0.0, 0.025] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
            plug_in(m)
        })
        return zone
    }
    // Monitor m now shows another feed: if you're in it, go with it.
    fn feed_changed(m) {
        if state.monitor != m { return }
        show_status()
        if state.viewing {
            leave()
            enter()
        }
    }

    // Worn on your own head (not someone else's).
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
    let bindings = []
    bindings.push(on(hook_zone, "ZoneDropped", fn(drop) {
        if drop.target.is_remote_headset == true { hang_up() }
    }))
    bindings.push(on(plug, "GrabStart", fn(event) { unplug() }))
    bindings.push(on(headset, "DataEvent", fn(event) {
        if event == "EquipmentAdded:equipment_head" && own_head() {
            state.worn = true
            if state.monitor < 0 { print("[remote_headset] plug the cord into a monitor first") }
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
        // Back on the next frame (the tick), so this press can't also reach
        // the scene's own B / Y handlers (they see viewing() still true).
        if state.viewing && (event.control == "ButtonB" || event.control == "ButtonY") { state.leave_requested = true }
        if event.control == "ButtonA" && state.worn { enter() }
        if state.viewing && (event.control == "LeftTrigger" || event.control == "RightTrigger") {
            state.triggers = true
            sync_fire()
        }
        if state.viewing && event.control == "LeftGrip" { hud.grip("left", true) }
        if state.viewing && event.control == "RightGrip" { hud.grip("right", true) }
    }))
    bindings.push(on_global("XrButtonUp", fn(event) {
        if state.viewing && (event.control == "LeftTrigger" || event.control == "RightTrigger") {
            state.triggers = false
            sync_fire()
        }
        if state.viewing && event.control == "LeftGrip" { hud.grip("left", false) }
        if state.viewing && event.control == "RightGrip" { hud.grip("right", false) }
    }))
    // Each frame: the cord (when an end moved), and while inside a unit,
    // its controls.
    let tick = on(world, "FrameTick", fn(event) {
        update_cord()
        if !state.viewing { return }
        if state.leave_requested {
            leave()
            return
        }
        let dt = event.dt_sec
        let current = state.unit
        if current["alive"] && !current.alive() {
            leave()
            return
        }
        let pose = head().world_trs()
        let aim = state.right
        if current["drive"] {
            // The HUD's stick while it's held, else the left thumbstick.
            hud.update(head_local(options["left"], pose), head_local(options["right"], pose))
            let stick = state.left
            if hud.held() { stick = hud.stick() }
            let throttle = 0.0 let steering = 0.0
            if Math.abs(stick[1]) > DEAD_ZONE { throttle = stick[1] }
            if Math.abs(stick[0]) > DEAD_ZONE { steering = stick[0] }
            current.drive({ throttle = throttle steering = steering brake = false })
        } else if Math.abs(state.left[0]) + Math.abs(state.left[1]) > Math.abs(aim[0]) + Math.abs(aim[1]) {
            aim = state.left
        }
        if Math.abs(aim[0]) > DEAD_ZONE || Math.abs(aim[1]) > DEAD_ZONE {
            current.camera.turn(-aim[0] * TURN_RATE * dt, aim[1] * TURN_RATE * dt)
            steer_report()
        }
        place_controller(shown.left, options["left"], pose)
        place_controller(shown.right, options["right"], pose)
    })
    bindings.push(tick)

    fn dispose() {
        leave()
        for binding in bindings { binding.remove() }
    }
    return {
        root = root headset = headset plug = plug socket = socket feed_changed = feed_changed dispose = dispose
        wearing = fn() { return state.worn } viewing = fn() { return state.viewing }
    }
}

import { anime_surface } from "../materials/anime_surface.mms"
import { ship_environment_material } from "../materials/ship_anime_materials.mms"
import { machine_pistol } from "../machine-pistol.mms"
import { apply_machine_pistol_impact, machine_pistol_facing } from "../weapons/ship_machine_pistol.mms"
import { plasma_cannon } from "../weapons/plasma_cannon.mms"
import { turret_damage } from "./turret_damage.mms"
import { rocket } from "../projectiles/rocket.mms"
import { status_light } from "./status_light.mms"

// A ceiling surveillance camera with a machine pistol beside it. A short
// light grey rod hangs from the ceiling (the origin) to a small junction box;
// below that the pan/tilt joint carries the camera, a grey matchbox body with
// a black lens tube along -Z and a red dot at the lens's centre, and, on a
// small cradle joined to the body by a short tube, a gun: a machine pistol or
// a plasma cannon or rocket launcher. The gun turns with the camera and sits close beside the
// lens, its muzzle far enough forward to show at the edge of the camera's
// image, so its shots and muzzle flash appear in captures and through the
// scope.
//
// It carries two cameras at the lens:
//   feed  a capture-target Camera3D: renders only when captured, into its
//         own texture (monitors sample it with Texture.camera(feed));
//   view  a CameraXR, off until someone looks through it (camera_scope
//         makes it the active headset camera, then hands back); its lens
//         is locked: the headset's eyes stay at the camera.
//
// options (all optional): name, label, yaw, pitch (radians; pitch negative
// looks down), fov (degrees, 70), resolution ([512, 288]), gun ("pistol",
// the default; "plasma", "rocket", or false). The launcher fires once every
// 12 seconds (rocket_cooldown: seconds) and reports its explosion via
// options.on_rocket_explosion(point); fast_rocket = true fires the fast
// silver round. health_scale (1) multiplies its hull and ammo box health.
// options.targets(): optional, what the turret may shoot at (players' and
// NPCs' heads), asked a few times a second while armed: { point, kind }
// entries (kind is handed back to on_shot). An optional alive() keeps a
// cached target eligible only while it can still be attacked. An entry with
// hostile = false is only watched: an armed turret passes it over (tracks
// and fires at the nearest hostile one instead); unarmed, it still notices
// and reports it (on_sighting).
// options.hostile(entry) supplies the current setting for this camera.
// options.in_area(entry): optional, whether a target entry is in the area
// the turret guards (its rooms; an entry may carry its room, worked out
// once for every turret). With it, the turret knows about everyone in
// its area, seen or not: it turns toward the nearest and fires once it has
// them in sight and on target. Without it, it notices only targets in
// range, in sight and not too far round from its aim.
// options.on_hit(hit): optional, each of its gun's hits (a pistol ray's, or
// a plasma bolt's with its other_zone), besides the world damage every hit
// does.
// options.on_sighting(): optional, as soon as an armed turret has someone in
// sight and every SIGHTING_SECONDS while it keeps them (a capture, say).
// options.on_shot(target): optional, each shot that lands while firing on a
// target in sight (every SHOT_SECONDS), with its entry: the scene decides
// what that does (a player's health, say; a turret's ray can't hit the
// local player, who has no hit zone).
// Returns { root, feed, view, eye (the view's frame), label, aim(yaw, pitch), turn(dyaw, dpitch),
// angles(), fire_start(), fire_end(), armed(), set_armed(on), scanning(),
// set_scanning(on), set_manual(on), set_awake(on) (off: it stops ticking
// and firing and keeps its aim, for a scene to use while nobody could see
// it or be seen by it), dispose() } (the fire calls do nothing
// without a gun; dispose before removing it).
let PITCH_LIMIT = 1.52
// The turret: how far it sees, how far round from its aim it notices, how
// often it looks, how fast it tracks and scans (rad/s), when it's on target
// (rad), how far it scans either side of its starting yaw, and how close to
// the target a blocking hit can be (m) and still count as in sight.
let TARGET_RANGE = 40.0
let TARGET_CONE = 1.3
let LOOK_SECONDS = 0.2
let TRACK_RATE = 1.6
let SCAN_RATE = 0.35
let ON_TARGET = 0.06
let SCAN_HALF_ANGLE = 0.8
let SIGHT_MARGIN = 1.0
let SHOT_SECONDS = 0.35
// Past this distance from the viewer the turret and its gun aren't drawn
// (just beyond TARGET_RANGE: it never shoots unseen). Only drawing switches:
// it still aims, its cameras still capture and its beams still show.
let DRAWN_WITHIN = 45.0
let ROCKET_COOLDOWN_SECONDS = 12.0
// How far along the barrel (launcher model units, scaled by 0.75) a round
// starts beyond the muzzle: clear of the hull hitbox (turret_damage), which
// reaches 0.15 m ahead of the camera, with the round's 0.055 m radius.
let ROCKET_CLEARANCE = 0.2
// A rocket turret aims this far below a target's point (a head) and fires
// only within ROCKET_ON_TARGET of it, with the round's own path clear from
// where it leaves. A round that passes over a player (who has no hit zone)
// bursts on whatever is behind them, out of its splash's reach; one aimed
// at their feet bursts beside them. The pistol's beam and the plasma bolt
// keep the point and ON_TARGET.
let ROCKET_AIM_DROP = 1.4
let ROCKET_ON_TARGET = 0.012
// The status light steps its pulse this often (it has twelve brightness
// levels a cycle, so 20 Hz shows every one); aiming moves every frame.
let LIGHT_SECONDS = 0.05
// Every turret runs from one shared frame callback (cheaper than one each).
let shared_tick = { turrets = [] handle = null }
fn tick_all(event: any) {
    Profile.begin("turret.tick")
    for entry in shared_tick.turrets {
        if entry.alive && entry.awake { entry.tick(event) }
    }
    Profile.end("turret.tick")
}
fn register_tick(tick: any) -> any {
    let entry = { tick = tick alive = true awake = true }
    shared_tick.turrets.push(entry)
    if !shared_tick.handle { shared_tick.handle = on(world, "FrameTick", tick_all) }
    return entry
}
let SIGHTING_SECONDS = 2.0
let ROD = 0.22
let BODY = [0.07, 0.05, 0.12]
let LENS_RADIUS = 0.018
let LENS_LENGTH = 0.05
// The pistol's grip, in the tilt frame: beside the body, a little below the
// lens axis (its barrel is about 0.09 m above the grip).
let GUN_SPOT = [0.1, -0.075, 0.03]
// From ship_machine_pistol's grip frame (+Y up, barrel along -Z).
let PISTOL_SCALE = 0.085
let PISTOL_HAND_OFFSET = 0.05

type SurveillanceCameraOptions = {
    name?: str
    label?: str
    yaw?: f32
    pitch?: f32
    fov?: f32
    resolution?: vec2
    gun?: any   // "pistol" (default), "plasma", "rocket" or false
    fast_rocket?: bool
    rocket_cooldown?: f32
    health_scale?: f32
    targets?: any
    in_area?: any
    hostile?: any
    on_hit?: any
    on_rocket_explosion?: any
    on_shot?: any
    on_sighting?: any
    on_stun?: any
    on_destroy?: any
}

export fn surveillance_camera(options: SurveillanceCameraOptions) -> any {
    let name = "surveillance_camera"
    let label = "Camera"
    let yaw = 0.0
    let pitch = -0.4
    // Not named fov: a local of that name hides the camera block's fov() call.
    let view_angle = 70.0
    let resolution = [512, 288]
    let gun_kind = "pistol"
    if options {
        if options["name"] != null { name = options.name }
        if options["label"] != null { label = options.label }
        if options["yaw"] != null { yaw = options.yaw }
        if options["pitch"] != null { pitch = options.pitch }
        if options["fov"] != null { view_angle = options.fov }
        if options["resolution"] != null { resolution = options.resolution }
        if options["gun"] == false { gun_kind = null }
        if options["gun"] == "plasma" { gun_kind = "plasma" }
        if options["gun"] == "rocket" { gun_kind = "rocket" }
    }
    let material = anime_surface()
    let grey = [0.62, 0.63, 0.65]
    let light_grey = [0.84, 0.85, 0.87]
    let feed = C3D.capture_target(resolution[0], resolution[1]) { name = name + "_feed" fov(view_angle) near(0.05) far(200.0) }
    let view = CXR.off() { name = name + "_view" lens("locked") far(200.0) }
    let lens_front = -BODY[2] / 2.0 - LENS_LENGTH
    // Where the feed and the view look from: things shown in the view (a
    // remote headset's controllers) hang here.
    let eye = T.position(0.0, 0.0, -BODY[2] / 2.0 - LENS_LENGTH - 0.01) { name = name + "_eye" feed view }
    // The status light on the body's back (status_light: green on watch,
    // yellow with someone in its area, red with them in sight).
    let status = status_light(name + "_status", 0.012)
    let status_spot = T.position(0.0, BODY[1] / 2.0 + 0.004, BODY[2] / 2.0 - 0.02) { status.root }
    let tilt = T.rotation(pitch, 0.0, 0.0) {
        name = name + "_tilt"
        Raycastable.disabled()
        status_spot
        CombineMesh {
            material
            T.scale(BODY[0], BODY[1], BODY[2]) { R.cube() { C.rgba(grey[0], grey[1], grey[2], 1.0) } }
            // R.cylinder runs from its origin up +Y: turned to run along -Z.
            T.position(0.0, 0.0, -BODY[2] / 2.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(2.0 * LENS_RADIUS, LENS_LENGTH, 2.0 * LENS_RADIUS) {
                R.cylinder() { C.rgba(0.05, 0.05, 0.06, 1.0) }
            }
            T.position(0.0, 0.0, lens_front).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.016, 0.003, 0.016) {
                R.cylinder() { C.rgba(0.95, 0.08, 0.06, 1.0) }
            }
        }
        eye
    }
    let pan = T.position(0.0, -ROD - 0.06, 0.0).rotation(0.0, yaw, 0.0) {
        name = name + "_pan"
        tilt
    }
    let root = T {
        name = name
        Raycastable.disabled()
        T {
            name = name + "_lod"
            LOD.radius(0.3) {
                CombineMesh {
                    material
                    T.position(0.0, -0.005, 0.0).scale(0.08, 0.01, 0.08) { R.cube() { C.rgba(light_grey[0], light_grey[1], light_grey[2], 1.0) } }
                    T.position(0.0, -ROD / 2.0, 0.0).scale(0.02, ROD, 0.02) { R.cube() { C.rgba(light_grey[0], light_grey[1], light_grey[2], 1.0) } }
                    // The junction box the camera hangs from.
                    T.position(0.0, -ROD - 0.025, 0.0).scale(0.06, 0.05, 0.06) { R.cube() { C.rgba(grey[0], grey[1], grey[2], 1.0) } }
                }
                pan
                LOD.level(DRAWN_WITHIN) {}
            }
        }
    }

    // The gun's frame: forward -Z, the grip at its origin (the barrel about
    // 0.09 m above), as ship_machine_pistol and the plasma cannon use.
    let gun = { fire_start = null fire_end = null }
    let gun_frame = null
    let launcher = { cooldown = 0.0 launch_at = null }
    if gun_kind == "pistol" {
        // Full auto, which players' pistols don't offer: 6 shots a second
        // while it's on target.
        let tool = machine_pistol({
            name = name + "_pistol" mode = "auto" length = 60.0 flash_size = 0.22 beam_radius = 0.012 ray_origin_offset = 0.18
            shot_sound = "assets/audio/tool/machine_pistol.wav" sample_seconds = 0.414 selector_hidden = true
            on_hit = fn(hit) {
                apply_machine_pistol_impact(hit.hit_point, hit.damage, machine_pistol_facing(hit))
                if options && options["on_hit"] { options.on_hit(hit) }
            }
        })
        gun.fire_start = fn() { tool.use_start({ user = null }) }
        gun.fire_end = fn() { tool.use_end() }
        let tool_root = tool.root
        gun_frame = T {
            T.position(0.0, 1.048425 * PISTOL_SCALE, PISTOL_HAND_OFFSET - 3.342659 * PISTOL_SCALE - 0.015) { tool_root }
            T.position(0.0, 0.0, PISTOL_HAND_OFFSET).rotation(0.0, Math.pi, 0.0).scale(PISTOL_SCALE, PISTOL_SCALE, PISTOL_SCALE) {
                GLTF("assets/models/sakura-machine-pistol.glb") { name = name + "_pistol_model" ship_environment_material(null) }
            }
        }
    }
    if gun_kind == "plasma" {
        let rifle = plasma_cannon(name + "_plasma", { on_hit = options["on_hit"] })
        gun.fire_start = fn() { rifle.use_start(null) }
        gun.fire_end = fn() { rifle.use_end() }
        let rifle_root = rifle.root
        gun_frame = T { rifle_root }
    }
    if gun_kind == "rocket" {
        let rocket_cooldown = ROCKET_COOLDOWN_SECONDS
        if options && options["rocket_cooldown"] != null { rocket_cooldown = options.rocket_cooldown }
        let fast_rocket = options != null && options["fast_rocket"] == true
        let launch_sound = AudioClip.wav("assets/audio/rocket_launcher.wav") { name = name + "_launch_sound" }
        let muzzle = T.position(0.00031, 0.12039, -0.18366) {
            name = name + "_rocket_muzzle"
            AudioOutput { launch_sound }
        }
        // Rounds leave from just past the hull's hitbox: the muzzle itself
        // is inside it, and a round started there hit its own turret.
        let launch_point = T.position(0.00031, 0.12039, -0.18366 - ROCKET_CLEARANCE) { name = name + "_rocket_launch" }
        // Same export correction and barrel origin as the handheld STA.
        gun_frame = T.position(0.0, -0.024, 0.0).scale(0.75, 0.75, 0.75) {
            T.position(0.191245, 0.0, 0.0).rotation(0.079284, 0.0, 0.0) {
                GLTF("assets/models/STA_launcher.glb") { name = name + "_sta_launcher" ship_environment_material(null) }
            }
            muzzle
            launch_point
        }
        launcher.launch_at = launch_point
        gun.fire_start = fn() {
            if launcher.cooldown > 0.0 { return }
            launcher.cooldown = rocket_cooldown
            launch_sound.play()
            rocket({
                pose = launch_point.world_trs() source_tool = root launcher_exhaust = true fast = fast_rocket
                on_hit = fn(hit) {
                    if options["on_rocket_explosion"] { options.on_rocket_explosion(hit.hit_point) }
                }
            })
        }
    }
    if gun_frame {
        let pistol = T.position(GUN_SPOT[0], GUN_SPOT[1], GUN_SPOT[2]) {
            name = name + "_gun"
            Raycastable.disabled()
            gun_frame
        }
        // The cradle under the gun, and the short tube from it to the
        // camera body's side.
        let cradle = CombineMesh {
            material
            T.position(GUN_SPOT[0], -0.04, -0.02).scale(0.04, 0.012, 0.12) { R.cube() { C.rgba(grey[0], grey[1], grey[2], 1.0) } }
            T.position(BODY[0] / 2.0, -0.02, -0.02).rotation(0.0, 0.0, -Math.pi / 2.0).scale(0.014, GUN_SPOT[0] - BODY[0] / 2.0, 0.014) {
                R.cylinder() { C.rgba(light_grey[0], light_grey[1], light_grey[2], 1.0) }
            }
        }
        tilt.attach(pistol)
        tilt.attach(cradle)
    }

    let damage = null
    let condition = { offline = false broken = false }
    if options && options["on_stun"] && options["on_destroy"] {
        let health_scale = 1.0
        if options["health_scale"] != null { health_scale = options.health_scale }
        damage = turret_damage(name, tilt, material, gun_kind, options.on_stun, options.on_destroy, health_scale)
    }
    let angles = { yaw = yaw pitch = pitch }
    fn aim(next_yaw: f32, next_pitch: f32) {
        angles.yaw = next_yaw
        angles.pitch = Math.clamp(next_pitch, -PITCH_LIMIT, PITCH_LIMIT)
        pan.update_transform([0.0, -ROD - 0.06, 0.0], [0.0, angles.yaw, 0.0], [1.0, 1.0, 1.0])
        tilt.update_transform([0.0, 0.0, 0.0], [angles.pitch, 0.0, 0.0], [1.0, 1.0, 1.0])
    }
    // The turret: armed, it turns toward anyone in sight (options.targets)
    // and fires once it's on them; scanning, with nobody in sight, it pans
    // back and forth about where it started. Someone steering it (manual,
    // through the scope) takes over both.
    let turret = {
        armed = false scanning = false manual = false firing = false
        home_yaw = yaw home_pitch = pitch sweep = 1.0 look = 0.0 target = null
        in_sight = false shot = 0.0 sighting = -1.0
    }
    fn wrap(angle: f32) -> f32 {
        let turn = 2.0 * Math.pi
        let a = angle - turn * Math.floor((angle + Math.pi) / turn)
        return a
    }
    fn step_toward(current: f32, wanted: f32, max_step: f32) -> f32 {
        let d = wrap(wanted - current)
        if d > max_step { d = max_step }
        if d < -max_step { d = -max_step }
        return current + d
    }
    fn hold_fire(on: bool) {
        if on == turret.firing { return }
        turret.firing = on
        if on && gun.fire_start && gun_kind != "rocket" { gun.fire_start() }
        if !on && gun.fire_end { gun.fire_end() }
    }
    // A world direction in the mount's frame (the turret's yaw and pitch are
    // local to it): a ceiling mount is unrotated, a truck's turns with it.
    fn to_mount(d: vec3) -> vec3 {
        let q = root.world_trs().rotation_quat_xyzw
        let x = -q[0] let y = -q[1] let z = -q[2] let w = q[3]
        let ix = w * d[0] + y * d[2] - z * d[1]
        let iy = w * d[1] + z * d[0] - x * d[2]
        let iz = w * d[2] + x * d[1] - y * d[0]
        let iw = -x * d[0] - y * d[1] - z * d[2]
        return [ix * w - iw * x - iy * z + iz * y, iy * w - iw * y - iz * x + ix * z, iz * w - iw * z - ix * y + iy * x]
    }
    fn sees(origin: vec3, point: vec3) -> bool {
        let d = [point[0] - origin[0], point[1] - origin[1], point[2] - origin[2]]
        let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        let hit = Physics.raycast(origin, d, distance, root)
        return hit == null || hit.distance > distance - SIGHT_MARGIN
    }
    fn target_alive(entry: any) -> bool { return entry && (!entry["alive"] || entry.alive()) }
    fn hostile(entry: any) -> bool {
        if options["hostile"] { return options.hostile(entry) }
        return entry["hostile"] != false
    }
    // A closer target behind cover should not mask a visible one in the room.
    fn find_target() -> any {
        turret.in_sight = false
        if !options || !options["targets"] { return null }
        let lens = tilt.world_trs().translation
        let eye_at = eye.world_trs().translation
        let area = options["in_area"]
        let best = null
        let best_d = TARGET_RANGE
        if area { best_d = 1000000.0 }
        for entry in options.targets() {
            if !target_alive(entry) || (turret.armed && !hostile(entry)) { continue }
            if area && !area(entry) { continue }
            let point = entry.point
            let d = [point[0] - lens[0], point[1] - lens[1], point[2] - lens[2]]
            let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
            if distance <= 0.5 || (distance >= best_d && (!area || turret.in_sight)) { continue }
            if !area {
                let m = to_mount(d)
                if Math.abs(wrap(Math.atan2(-m[0], -m[2]) - angles.yaw)) >= TARGET_CONE { continue }
            }
            let visible = sees(eye_at, point)
            if visible || (area && !turret.in_sight && distance < best_d) {
                best = entry
                best_d = distance
                turret.in_sight = visible
            }
        }
        return best
    }
    // Green on watch, yellow with someone in its area (or noticed), red with
    // them in sight; colours touched only when they change.
    fn update_light(dt: f32) {
        let mode = 0
        if turret.target {
            mode = 1
            if turret.in_sight { mode = 2 }
        }
        status.update(mode, dt)
    }
    // Every camera watches (it notices who's in its area and whether it sees
    // them, and reports sightings); only an armed one turns to track and
    // fires. Someone steering it (manual) pauses all of that.
    let light_clock = { elapsed = 0.0 }
    fn turret_tick(event: any) {
        let dt = event.dt_sec
        if launcher.cooldown > 0.0 { launcher.cooldown = launcher.cooldown - dt }
        light_clock.elapsed = light_clock.elapsed + dt
        if light_clock.elapsed >= LIGHT_SECONDS {
            update_light(light_clock.elapsed)
            light_clock.elapsed = 0.0
        }
        if turret.manual {
            hold_fire(false)
            turret.target = null
            turret.in_sight = false
            return
        }
        if turret.target && !target_alive(turret.target) {
            turret.target = null
            turret.in_sight = false
            turret.look = 0.0
        }
        turret.look = turret.look - dt
        if turret.look <= 0.0 {
            turret.look = LOOK_SECONDS
            Profile.begin("turret.find_target")
            turret.target = find_target()
            Profile.end("turret.find_target")
        }
        // In sight: tell the scene now, then every SIGHTING_SECONDS.
        if turret.target && turret.in_sight && options["on_sighting"] {
            turret.sighting = turret.sighting - dt
            if turret.sighting <= 0.0 {
                turret.sighting = SIGHTING_SECONDS
                options.on_sighting()
            }
        } else { turret.sighting = -1.0 }
        // A target picked before arming (or before it stopped being hostile)
        // waits for the next look.
        if turret.target && turret.armed && !hostile(turret.target) {
            turret.target = null
            turret.in_sight = false
            turret.look = 0.0
        }
        if turret.target && turret.armed {
            let point = turret.target.point
            if gun_kind == "rocket" { point = [point[0], point[1] - ROCKET_AIM_DROP, point[2]] }
            let lens = tilt.world_trs().translation
            let d = to_mount([point[0] - lens[0], point[1] - lens[1], point[2] - lens[2]])
            let wanted_yaw = Math.atan2(-d[0], -d[2])
            let wanted_pitch = Math.atan2(d[1], Math.sqrt(d[0] * d[0] + d[2] * d[2]))
            aim(step_toward(angles.yaw, wanted_yaw, TRACK_RATE * dt), step_toward(angles.pitch, wanted_pitch, TRACK_RATE * dt))
            // Aware of it anywhere in its area; firing only once it's in sight.
            let on_target = ON_TARGET
            if gun_kind == "rocket" { on_target = ROCKET_ON_TARGET }
            let firing = turret.in_sight && Math.abs(wrap(wanted_yaw - angles.yaw)) < on_target && Math.abs(wanted_pitch - angles.pitch) < on_target
            hold_fire(firing)
            // Its round's path, from where it leaves: the lens can see a head
            // over a ledge the round would clip.
            if firing && gun_kind == "rocket" && launcher.cooldown <= 0.0 && sees(launcher.launch_at.world_trs().translation, point) {
                gun.fire_start()
            }
            if firing && gun_kind != "rocket" && options["on_shot"] {
                turret.shot = turret.shot + dt
                if turret.shot >= SHOT_SECONDS {
                    turret.shot = 0.0
                    options.on_shot(turret.target)
                }
            } else { turret.shot = 0.0 }
            return
        }
        hold_fire(false)
        turret.shot = 0.0
        if turret.scanning {
            let next = angles.yaw + turret.sweep * SCAN_RATE * dt
            if wrap(next - turret.home_yaw) > SCAN_HALF_ANGLE { turret.sweep = -1.0 }
            if wrap(next - turret.home_yaw) < -SCAN_HALF_ANGLE { turret.sweep = 1.0 }
            aim(next, step_toward(angles.pitch, turret.home_pitch, SCAN_RATE * dt))
        }
    }
    let tick = register_tick(turret_tick)
    fn set_damage_state(offline: bool, broken: bool, ammo: bool) {
        if condition.broken { return }
        let repaired = condition.offline && !offline
        condition.offline = offline
        condition.broken = broken
        if offline {
            hold_fire(false)
            if gun.fire_end { gun.fire_end() }
        }
        if repaired && damage { damage.repair() }
        if broken {
            tick.alive = false
            if damage { damage.destroy(ammo) }
            root.set_rendered(false)
        }
    }
    return {
        root = root feed = feed view = view eye = eye label = label aim = aim
        turn = fn(dyaw, dpitch) { if !condition.offline { aim(angles.yaw + dyaw, angles.pitch + dpitch) } }
        angles = fn() { return { yaw = angles.yaw pitch = angles.pitch } }
        fire_start = fn() { if !condition.offline && gun.fire_start { gun.fire_start() } }
        fire_end = fn() { if gun.fire_end { gun.fire_end() } }
        alive = fn() { return !condition.offline }
        hit_hull = fn(amount) { if damage && !condition.broken { damage.hit_hull(amount) } }
        set_damage_state = set_damage_state
        armed = fn() { return turret.armed }
        // Whether it has noticed someone in its area, and whether it's
        // attacking them (armed, with them in sight): for monitor lights.
        watch_state = fn() {
            return { noticed = turret.target != null attacking = turret.armed && turret.target != null && turret.in_sight }
        }
        // Without a gun there's nothing to arm: it only watches.
        set_armed = fn(on) { turret.armed = on == true && gun_frame != null }
        scanning = fn() { return turret.scanning }
        set_scanning = fn(on) { turret.scanning = on == true }
        // Someone is steering it: no tracking or scanning meanwhile.
        set_manual = fn(on) {
            turret.manual = on == true || condition.offline
            if turret.manual { hold_fire(false) }
        }
        set_awake = fn(on) {
            if tick.awake == on { return }
            tick.awake = on
            if !on {
                hold_fire(false)
                turret.target = null
                turret.in_sight = false
                turret.look = 0.0
            }
        }
        // Before removing it: stop firing and the turret's ticking.
        dispose = fn() {
            if damage { damage.dispose() }
            hold_fire(false)
            if gun.fire_end { gun.fire_end() }
            tick.alive = false
        }
    }
}

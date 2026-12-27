import { emissive_surface } from "./materials/emissive_surface.mms"

// Independent hitscan projectile slot. The caller owns muzzle, sound and cadence.
// launch({ pose, source_tool, source_user, on_hit, follow? }) takes copied world TRS.
// follow (the aim transform the pose came from) starts the ray where the muzzle
// is when it's cast, or a shooter running forward would be hit by their own
// ray, cast a frame later from where the muzzle was. It also starts the visible beam at
// where the muzzle is when the ray answers, so a shooter on the move doesn't
// leave it behind (see show); the beam then stays put in the world, running
// to where the shot landed. The raycaster stays in this independent root,
// since a raycaster under a held gun is classified by the player's input rig
// above it (cursor or pointer rays) instead of casting from the muzzle.
// Reuse a slot after its short animation finishes; concurrent shots need separate slots.
// The beam waits for the raycast (about a frame), then runs from the muzzle to
// the hit, or its full length on a miss, so it never shows through cover.
export fn laser(options) {
    let label = "laser"
    if options["name"] != null { label = options.name }
    let beam_name = label + "_beam"
    if options["beam_name"] != null { beam_name = options.beam_name }
    let length = 40.0
    if options["length"] != null { length = options.length }
    let radius = 0.008
    if options["beam_radius"] != null { radius = options.beam_radius }
    let origin_offset = 0.0
    if options["ray_origin_offset"] != null { origin_offset = options.ray_origin_offset }
    let beats_per_second = 2.0
    if options["beats_per_second"] != null { beats_per_second = options.beats_per_second }
    let emission = Emissive.off()
    let raycaster = Raycast.event_driven().parent_forward(true).nearest_hit_only(true).max_distance(length) {
        name = label + "_raycaster"
    }

    // Hidden (not drawn at all) between shots; show() reveals it, the shot's
    // end hides it again. A zero-scaled beam would still cost a draw.
    let beam = T.position(0.0, 0.0, -origin_offset - length / 2.0) {
        name = beam_name
        T.position(0.0, 0.0, length / 2.0).rotation(-1.57079633, 0.0, 0.0) {
            R.cylinder(radius, length, 8) {
                emissive_surface()
                C.rgba(1.0, 0.12, 0.06, 1.0)
                emission
            }
        }
    }

    let animation = Animation.paused().length(0.04 * beats_per_second) {
        name = label + "_shot"
        Keyframe.at(0.0) {}
        Keyframe.at(0.04 * beats_per_second) {
            beam.set_rendered(false)
            emission.off()
        }
    }

    let root = T {
        name = label + "_flight"
        Raycastable.disabled()
        beam
        T.position(0.0, 0.0, -origin_offset) { raycaster }
        animation
    }
    root
    beam.set_rendered(false)
    // waiting: a shot whose raycast hasn't answered yet. pending_hit: that
    // shot is a local one, so a hit reaches on_hit.
    let flight_state = { pending_hit = false waiting = false context = null follow = null pose = null }

    // The rotation turning -Z onto the unit direction d.
    fn facing(d) {
        let w = 1.0 - d[2]
        if w < 0.000001 { return [0.0, 1.0, 0.0, 0.0] }
        let n = Math.sqrt(d[1] * d[1] + d[0] * d[0] + w * w)
        return [d[1] / n, -d[0] / n, 0.0, w / n]
    }
    // The beam from the muzzle, `distance` long. The ray answers about a frame
    // after the shot; with follow, the root moves once, to where the muzzle is
    // now, turned toward end (where the shot landed, or its full length's
    // end on a miss), and the beam stays there in the world.
    fn show(distance, end) {
        let follow = flight_state.follow
        if follow && end {
            let pose = flight_state.pose
            let s = follow.world_trs().translation
            let d = [end[0] - s[0], end[1] - s[1], end[2] - s[2]]
            let span = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
            if span > origin_offset + 0.01 {
                root.world_trs({ translation = s rotation_quat_xyzw = facing([d[0] / span, d[1] / span, d[2] / span])
                    scale = pose.scale })
                distance = span - origin_offset
            }
        }
        root.attach(beam)
        beam.update_transform([0.0, 0.0, -origin_offset - distance / 2.0], [0.0, 0.0, 0.0],
            [1.0, 1.0, distance / length])
        beam.set_rendered(true)
        emission.set_intensity(12.0)
        animation.play()
    }
    // Where a miss's full length ends, from the shot's pose.
    fn miss_end() {
        let pose = flight_state.pose
        if !pose { return null }
        let q = pose.rotation_quat_xyzw
        let f = [-2.0 * (q[0] * q[2] + q[3] * q[1]), -2.0 * (q[1] * q[2] - q[3] * q[0]),
            -(1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]))]
        let reach = origin_offset + length
        let p = pose.translation
        return [p[0] + f[0] * reach, p[1] + f[1] * reach, p[2] + f[2] * reach]
    }

    on(raycaster, "RayIntersected", fn(event) {
        if event.raycaster != raycaster || !flight_state.waiting { return }
        flight_state.waiting = false
        show(event.distance, event.hit_point)
        if flight_state.pending_hit {
            flight_state.pending_hit = false
            // A rocket in flight (projectiles/rocket.mms) goes up where it
            // is; last, since its target is gone then.
            let shot_down = null
            if event.renderable.is_alive() { shot_down = event.renderable["shot_down"] }
            let context = flight_state.context
            let hit = {
                projectile = root raycaster = raycaster renderable = event.renderable
                hit_point = event.hit_point direction = event.direction normal = event.normal origin = event.origin distance = event.distance
                source_tool = context.source_tool source_user = context.source_user
                damage = context.damage
            }
            if context.on_hit != null { context.on_hit(hit) }
            if shot_down != null { shot_down() }
        }
    })
    on(raycaster, "RayMissed", fn(event) {
        if !flight_state.waiting { return }
        flight_state.waiting = false
        flight_state.pending_hit = false
        show(length, miss_end())
    })

    fn launch(spec) {
        // Copy the launch context so later tool/user changes cannot retag a hit.
        let damage=1.0
        if spec["damage"]!=null {damage=spec.damage}
        flight_state.context = { source_tool = spec.source_tool source_user = spec.source_user damage=damage on_hit = spec.on_hit }
        flight_state.pending_hit = true
        flight_state.waiting = true
        flight_state.follow = spec["follow"]
        flight_state.pose = spec.pose
        root.world_trs(spec.pose)
        if spec["follow"] { raycaster.request_raycast_from(spec.follow) } else { raycaster.request_raycast() }
    }

    // A remote shot: its own raycast sets the beam's length, but no hit is
    // reported, since the shooter's peer owns the hit.
    fn play_visual(pose) {
        flight_state.pending_hit = false
        flight_state.waiting = true
        flight_state.follow = null
        root.world_trs(pose)
        raycaster.request_raycast()
    }

    return { root = root animation = animation raycaster = raycaster launch = launch play_visual = play_visual }
}

// A performance recording around the Mittens coming out, under
// MITTENS_PROFILE=1 (otherwise it does nothing). Once a second it keeps
// Performance.get_timings_per_frame() with what the scene was doing: how
// many raiders are out, the room you're in, how long since the security
// headset was last looked through, and where you are. It holds the last
// BEFORE seconds as a baseline; once START_AT raiders are out it records
// WITH seconds more, then saves the lot (phase "before" or "with" on each
// line) with Performance.save_benchmark to benchmarks/perf-<UTC time>.mms
// and prints the path. It arms again once the raiders are all gone.
//
// radio_tower_benchmark({ raiders() (how many are out), room() (the
// station's room, or "outside"), viewing() (whether the headset is in
// use), position() (the local player's, [x, y, z]) }).
let BEFORE = 30
let WITH = 60
let START_AT = 3

type RadioTowerBenchmarkOptions = {
    raiders: any
    room: any
    viewing: any
    position: any
}

export fn radio_tower_benchmark(options: RadioTowerBenchmarkOptions) -> any {
    if !Profile.enabled() { return null }
    let state = { elapsed = 0.0 since_view = 1000.0 before = [] taken = 0 with = [] recording = false armed = true }
    print("[benchmark] armed: " + WITH + " s recording once " + START_AT + " Mittens are out (with the "
        + BEFORE + " s before as a baseline)")
    fn row(t: any, phase: str, raiders: f32) -> any {
        let p = options.position()
        return {
            phase = phase raiders = raiders room = options.room() since_view = Math.round(state.since_view)
            x = p[0] y = p[1] z = p[2]
            fps = t.fps frame_ms = t.frame_ms worst_frame_ms = t.worst_frame_ms
            update_ms = t.update_ms script_ms = t.script_ms systems_ms = t.systems_ms
            prep_ms = t.prep_ms record_ms = t.record_ms wait_ms = t.wait_ms
            xr_ms = t.xr_ms gpu_done_ms = t.gpu_done_ms end_frame_ms = t.end_frame_ms
            display_lead_ms = t["display_lead_ms"] overlapped = t.overlapped
            window_ms = t.window_ms between_ms = t.between_ms
            gpu_ms = t["gpu_ms"] views = t.views
            components = t.components drawn = t.drawn renderables = t.renderables
            lights = t.lights drawn_lights = t.drawn_lights skinned = t.skinned drawn_skinned = t.drawn_skinned
            skins_updated = t.skins_updated joints_updated = t.joints_updated
            signals = t.signals signals_top = t.signals_top
            zone_sensors = t.zone_sensors zone_movers = t.zone_movers zone_pairs = t.zone_pairs zone_overlaps = t.zone_overlaps
            physics_steps = t.physics_steps step_bodies = t.step_bodies step_resting = t.step_resting step_moved = t.step_moved
            raycasts = t.raycasts tree_rebuilds = t.tree_rebuilds tree_patches = t.tree_patches tree_nodes = t.tree_nodes
            phases = t.phases profile = t.profile
        }
    }
    fn save() {
        // The baseline is a ring: oldest first from where the next would go.
        let rows = []
        let n = len(state.before)
        for i in range(n) { rows.push(state.before[(state.taken + i) % n]) }
        for r in state.with { rows.push(r) }
        let path = Performance.save_benchmark(rows)
        print("[benchmark] saved " + len(state.before) + " s before and " + len(state.with)
            + " s with the Mittens to " + path)
        state.before = []
        state.taken = 0
        state.with = []
        state.recording = false
    }
    on_global("FrameTick", fn(event) {
        if options.viewing() { state.since_view = 0.0 } else { state.since_view = state.since_view + event.dt_sec }
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed < 1.0 { return }
        state.elapsed = 0.0
        let raiders = options.raiders()
        if !state.armed {
            if raiders == 0 {
                state.armed = true
                print("[benchmark] armed again")
            }
            return
        }
        let t = Performance.get_timings_per_frame()
        if !state.recording {
            if raiders >= START_AT {
                state.recording = true
                print("[benchmark] " + raiders + " Mittens out: recording " + WITH + " s")
            } else {
                let r = row(t, "before", raiders)
                if len(state.before) < BEFORE { state.before.push(r) } else { state.before[state.taken % BEFORE] = r }
                state.taken = state.taken + 1
                return
            }
        }
        state.with.push(row(t, "with", raiders))
        if len(state.with) >= WITH {
            save()
            state.armed = false
        }
    })
    return {}
}

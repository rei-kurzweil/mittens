import { laser } from "./laser.mms"
import { muzzle_flash } from "./muzzle-flash.mms"
import { mini_explosion } from "./mini-explosion.mms"
import { ui_unlit_material } from "./materials/ui_unlit.mms"
import { pistol_replication } from "./network/pistol_replication.mms"

// Shot sounds play at 60% of the clip's level. A semi shot plays the whole
// sample; a burst or auto shot only as much of it as there is time for
// before the next (the crack, not the tail), so the sample repeats at the
// firing rate, each on its own voice so overlapping shots don't cut each
// other off. Clips of one file share its decoded samples. options.shot_sound
// and options.sample_seconds swap the clip (the turrets keep the original).
let SHOT_GAIN = 0.6
let SHOT_SOUND = "assets/audio/tool/machine_gun_3.wav"
let SAMPLE_SECONDS = 0.490
// Full auto: a shot this often while the trigger is held (turrets; the
// full-auto pistol passes its own options.auto_interval). The selector
// offers Burst, or Auto in its place with options.auto_selector.
let AUTO_INTERVAL = 1.0 / 6.0
// Every shot's aim offset is scaled by this (0.8: 20% tighter).
let SPREAD = 0.8
// Full auto opens up: a rested gun's first shot goes straight, its second is
// 0.4 degrees off (SECOND_SHOT of a burst's second, 0.55), its third a little
// wider than a burst's second, and the rest take the recoil offsets in turn,
// each AUTO_BLOOM_PER_SHOT wider than the last, up to AUTO_BLOOM_MAX times.
// How far it has opened (the kick, in shots) settles KICK_RECOVERY shots a
// second, counted from how long ago the last shot was, past the firing
// interval and KICK_REST seconds (a slow frame's delay is no pause). Holding
// the trigger doesn't settle it, and neither does tapping it as fast: only a
// pause does (from fully open, about a second).
let AUTO_BLOOM_PER_SHOT = 0.12
let AUTO_BLOOM_MAX = 2.0
let SECOND_SHOT = 0.727
let KICK_MAX = 1.0 + (AUTO_BLOOM_MAX - 1.0) / AUTO_BLOOM_PER_SHOT
let KICK_RECOVERY = 8.0
let KICK_REST = 0.05

type MachinePistolOptions = {
    length: f32
    beam_radius: f32
    ray_origin_offset: f32
    name?: str
    beats_per_second?: f32
    mode?: str   // "semi", "burst", "auto" or "safe"
    auto_selector?: bool
    auto_interval?: f32
    selector_hidden?: bool
    shot_sound?: str
    sample_seconds?: f32
    ammunition?: f32   // unlimited without it
    socket?: any
    weapon_id?: str
    can_fire?: any
    on_hit?: any
    on_shot?: any
}

// Safe blocks firing. Semi-auto fires once and Burst fires three shots per
// press; Auto (set_mode("auto") or options.mode) fires until released.
export fn machine_pistol(options: MachinePistolOptions) -> any {
    let label = "machine_pistol"
    if options["name"] != null { label = options.name }
    let beats_per_second = 2.0
    if options["beats_per_second"] != null { beats_per_second = options.beats_per_second }
    // Burst shot spacing: 35%, then another 25%, slower than the original
    // 5%-faster cadence, then 30% slower again (about 13 shots a second).
    let shot_interval = (2.5 / 75.0) / 1.05 * 1.35 * 1.25 / 0.7
    // 5% faster spacing and repeat cadence, then a 10% longer cooldown.
    let burst_interval = 0.45 / 1.05 * 1.1
    let semi_shot_interval = 0.45 / (1.4 * 1.15 * 1.5)
    let auto_interval = AUTO_INTERVAL
    if options["auto_interval"] != null { auto_interval = options.auto_interval }
    let shot_sound_uri = SHOT_SOUND
    if options["shot_sound"] != null { shot_sound_uri = options.shot_sound }
    let sample_seconds = SAMPLE_SECONDS
    if options["sample_seconds"] != null { sample_seconds = options.sample_seconds }
    let device_state = { firing = false cancelled = false trigger_held = false mode = "semi" burst_mode = "semi" bursts_fired = 0 shots_fired = 0 auto_shots = 0 kick = 0.0 sprayed = 0 last_auto = null ammunition = null user = null requested_user = null tool = null }
    // A null limit preserves unlimited ammunition for existing callers.
    if options["ammunition"] != null {
        device_state.ammunition = Math.floor(options.ammunition)
        if device_state.ammunition < 0 { device_state.ammunition = 0 }
    }
    // A ray set per burst shot: each shot's rays differ and outlive the next shot.
    let flash = muzzle_flash({ name = label beats_per_second = beats_per_second ray_sets = 6 })
    // One voice per shot slot.
    let voices = []
    for index in range(6) {
        let voice = AudioClip.wav(shot_sound_uri) { name = label + "_sound_" + index AudioGain(SHOT_GAIN) }
        voices.push(voice)
    }
    // mode 0 (semi): the whole sample; 1 (burst) or 2 (auto): one shot
    // interval of it.
    let burst_slice = Math.min(shot_interval, sample_seconds) * beats_per_second
    let auto_slice = Math.min(auto_interval, sample_seconds) * beats_per_second
    fn shot_sound(index: f32, mode: f32) {
        if mode == 0.0 { voices[index].play() }
        else if mode == 1.0 { voices[index].play_for(burst_slice) }
        else { voices[index].play_for(auto_slice) }
    }
    let completion = T { name = label + "_completion" }
    // The burst's shots, each with its own beam and a fixed aim offset
    // (pitch, yaw) climbing like recoil; offsets are 80% of the old spread,
    // then SPREAD of that.
    let shot_names = ["first", "second", "third", "fourth", "fifth", "sixth"]
    let aim_offsets = []
    for offset in [[0.0, 0.0], [0.0072, 0.0096], [0.0144, -0.02], [0.0192, 0.016], [0.0096, -0.024], [0.024, 0.004]] {
        aim_offsets.push([offset[0] * SPREAD, offset[1] * SPREAD])
    }
    let aims = []
    let lasers = []
    for index in range(len(shot_names)) {
        let offset = aim_offsets[index]
        // Bind with let: a component written inline as an argument stays unbuilt.
        let aim = T.rotation(offset[0], offset[1], 0.0) { name = label + "_" + shot_names[index] + "_aim" }
        aims.push(aim)
        lasers.push(laser({ name = label + "_" + shot_names[index] length = options.length beam_radius = options.beam_radius
            ray_origin_offset = options.ray_origin_offset beats_per_second = beats_per_second }))
    }
    let projectiles = []
    for shot in lasers { projectiles.push(shot.root) }
    let first = lasers[0]
    let first_aim = aims[0]
    let network = null
    if options["socket"] {
        let slots = lasers
        fn play_remote(index: f32, pose: any, mode: f32) {
            let slot = slots[index]
            slot.play_visual(pose)
            flash.play_shot(index)
            shot_sound(index, mode)
        }
        network = pistol_replication({ socket = options.socket name = options.weapon_id play = play_remote })
    }
    fn default_impact(hit: any) {
        let impact = mini_explosion(hit.hit_point, beats_per_second)
        impact.root
        impact.animation.play()
    }
    let on_hit = default_impact
    if options["on_hit"] != null { on_hit = options.on_hit }
    fn can_fire(user: any) -> bool { return !options["can_fire"] || options.can_fire(user) }
    fn emit_shot(projectile: any, aim: any, index: f32) {
        if !can_fire(device_state.user) { return }
        if !device_state.cancelled && (device_state.ammunition == null || device_state.ammunition > 0) {
            // Spend synchronously at the actual shot, including each burst keyframe.
            if device_state.ammunition != null { device_state.ammunition = device_state.ammunition - 1 }
            flash.play_shot(index)
            let damage = 3.0
            if device_state.burst_mode == "burst" { damage = 2.0 }
            if device_state.burst_mode == "auto" { damage = 1.5 }
            let pose = aim.world_trs()
            projectile.launch({ pose = pose source_tool = device_state.tool source_user = device_state.user damage=damage on_hit = on_hit
                follow = aim })
            if options["on_shot"] { options.on_shot(pose, device_state.burst_mode) }
            if network { network.shot(index, pose, device_state.burst_mode) }
            emit_data(completion, "ShotFired")
        }
    }
    fn request_shot(projectile: any, aim: any, event: str) {
        // Lookahead must not mutate projectile hit state or spend ammunition.
        // These ordinary events run only at visual time, for every ammo policy.
        emit_data(completion,event)
    }
    let step = shot_interval * beats_per_second
    let semi = Animation.paused().length(semi_shot_interval * beats_per_second) {
        name = label + "_semi"
        Keyframe.at(0.0) { shot_sound(0, 0.0) }
        Keyframe.at(0.0) { request_shot(first, first_aim, "Fire0") }
        Keyframe.at(semi_shot_interval * beats_per_second) { emit_data(completion, "BurstComplete") }
    }
    let burst = Animation.paused().length(burst_interval * beats_per_second) {
        name = label + "_burst"
        // Three shots, each with its own slice of the sample.
        Keyframe.at(0.0) { shot_sound(0, 1.0) }
        Keyframe.at(0.0) { request_shot(first, first_aim, "Fire0") }
        Keyframe.at(step) { shot_sound(1, 1.0) }
        Keyframe.at(step) { request_shot(lasers[1], aims[1], "Fire1") }
        Keyframe.at(2.0 * step) { shot_sound(2, 1.0) }
        Keyframe.at(2.0 * step) { request_shot(lasers[2], aims[2], "Fire2") }
        Keyframe.at(burst_interval * beats_per_second) { emit_data(completion, "BurstComplete") }
    }
    // The kick left at this shot, from the time since the last one.
    fn settled_kick(now: f32) -> f32 {
        if device_state.last_auto == null { return 0.0 }
        let rest = Math.max(0.0, now - device_state.last_auto - auto_interval - KICK_REST)
        return Math.max(0.0, device_state.kick - rest * KICK_RECOVERY)
    }
    // One auto shot per run, through the six slots in turn (their aim
    // offsets make the spray); AutoCycle runs it again while held.
    fn auto_shot() {
        let shot = device_state.auto_shots
        let index = shot % 6
        device_state.auto_shots = shot + 1
        // Straight from rest. Up to one shot of kick: that much of the second
        // shot's offset, to the other side of the third's. Past it: the next
        // recoil offset, wider with the kick.
        let now = Performance.now_seconds()
        let kick = settled_kick(now)
        let offset = [aim_offsets[1][0] * kick * SECOND_SHOT, -aim_offsets[1][1] * kick * SECOND_SHOT]
        if kick > 1.0 {
            let opened = kick - 1.0
            let pattern = aim_offsets[1 + device_state.sprayed % 5]
            let bloom = 1.0 + AUTO_BLOOM_PER_SHOT * opened
            if opened < 1.0 { bloom = SECOND_SHOT + (1.0 + AUTO_BLOOM_PER_SHOT - SECOND_SHOT) * opened }
            offset = [pattern[0] * bloom, pattern[1] * bloom]
            device_state.sprayed = device_state.sprayed + 1
        } else { device_state.sprayed = 0 }
        device_state.kick = Math.min(kick + 1.0, KICK_MAX)
        device_state.last_auto = now
        aims[index].update_transform([0.0, 0.0, 0.0], [offset[0], offset[1], 0.0], [1.0, 1.0, 1.0])
        shot_sound(index, 2.0)
        request_shot(lasers[index], aims[index], "Fire" + index)
    }
    // Back to the fixed offsets (bursts use them) after a widened spray.
    fn reset_aims() {
        for i in range(len(aims)) {
            aims[i].update_transform([0.0, 0.0, 0.0], [aim_offsets[i][0], aim_offsets[i][1], 0.0], [1.0, 1.0, 1.0])
        }
    }
    let auto = Animation.paused().length(auto_interval * beats_per_second) {
        name = label + "_auto"
        Keyframe.at(0.0) { auto_shot() }
        Keyframe.at(auto_interval * beats_per_second) { emit_data(completion, "AutoCycle") }
    }
    fn begin_fire() {
        if device_state.ammunition != null && device_state.ammunition <= 0 { return }
        if !can_fire(device_state.requested_user) { return }
        device_state.user = device_state.requested_user
        device_state.firing = true
        device_state.cancelled = false
        device_state.burst_mode = device_state.mode
        device_state.bursts_fired = device_state.bursts_fired + 1
        if device_state.mode == "burst" {
            if device_state.auto_shots > 0 { reset_aims() }
            device_state.auto_shots = 0
            burst.play()
        }
        else if device_state.mode == "auto" {
            device_state.auto_shots = 0
            auto.play()
        }
        else { semi.play() }
    }
    on(completion, "DataEvent", fn(event) {
        for index in range(len(lasers)) {
            if event == "Fire" + index { emit_shot(lasers[index], aims[index], index) }
        }
        if event == "BurstComplete" {
            device_state.firing = false
        }
        if event == "AutoCycle" {
            let more = device_state.trigger_held && !device_state.cancelled && device_state.mode == "auto"
                && (device_state.ammunition == null || device_state.ammunition > 0) && can_fire(device_state.user)
            if more { auto.play() } else { device_state.firing = false }
        }
        if event == "ShotFired" {
            device_state.shots_fired = device_state.shots_fired + 1
            if device_state.ammunition != null && device_state.ammunition <= 0 {
                device_state.cancelled = true
                device_state.firing = false
            }
        }
    })
    let root = T {
        name = label + "_root"
        Raycastable.disabled()
        flash.root
        for aim in aims { aim }
        completion
        AudioOutput { for voice in voices { voice } }
        semi
        burst
        auto
    }
    device_state.tool = root
    fn use_start(context: any) -> bool {
        if !can_fire(context.user) { return false }
        if device_state.ammunition != null && device_state.ammunition <= 0 { return false }
        if device_state.trigger_held { return false }
        device_state.trigger_held = true
        device_state.requested_user = context.user
        if device_state.firing || device_state.mode == "safe" { return false }
        begin_fire()
        return true
    }
    fn use_end() {
        device_state.cancelled = true
        device_state.trigger_held = false
        flash.stop()
    }
    let semi_label = Text { name = label + "_mode_semi_label" "# Semi-auto" }
    let burst_label = Text { name = label + "_mode_burst_label" "  Burst" }
    let auto_label = Text { name = label + "_mode_auto_label" "  Auto" }
    let safe_label = Text { name = label + "_mode_safe_label" "  Safe" }
    fn set_mode(mode: str) -> bool {
        if mode != "semi" && mode != "burst" && mode != "safe" && mode != "auto" { return false }
        if mode == "safe" && device_state.firing {
            device_state.cancelled = true
            flash.stop()
        }
        device_state.mode = mode
        semi_label.set_text("  Semi-auto")
        burst_label.set_text("  Burst")
        auto_label.set_text("  Auto")
        safe_label.set_text("  Safe")
        if mode == "semi" { semi_label.set_text("# Semi-auto") }
        if mode == "burst" { burst_label.set_text("# Burst") }
        if mode == "auto" { auto_label.set_text("# Auto") }
        if mode == "safe" { safe_label.set_text("# Safe") }
        return true
    }
    fn mode_option(mode: str, text: any) -> any {
        let row = T {
            name = label + "_mode_" + mode
            Option {}
            Grabbable.off()
            Raycastable.click_only() { interaction_priority(150.0) }
            Style {
                display("flex") width(14.0) height(6.0) padding_xy(0.8, 0.0)
                align_items("center") font_size(1.7)
                color([0.0, 0.0, 0.0, 1.0])
                background_color([1.0, 0.86, 0.90, 1.0]) background_z(-0.04)
            }
            T.position(0.0, 0.0, 0.03) {
                // Keep the same hit target when the pointer moves across the label.
                Raycastable.disabled()
                text
            }
        }
        on(row, "Click", fn(event) { set_mode(mode) })
        return row
    }
    let mode_selector = T.scale(0.0018, 0.0018, 0.0018) {
        name = label + "_mode_selector"
        Selectable.off()
        ui_unlit_material()
        Grabbable.off()
        LayoutRoot {
            available_width(14.0)
            T {
                name = label + "_mode_options"
                Selection.root("#" + label + "_mode_options").visual_feedback(false) { name = label + "_mode_selection" }
                Style { display("flex") flex_direction("column") width(14.0) row_gap(0.5) }
                mode_option("safe", safe_label)
                mode_option("semi", semi_label)
                if options["auto_selector"] { mode_option("auto", auto_label) }
                if !options["auto_selector"] { mode_option("burst", burst_label) }
            }
        }
    }
    // The label the selector doesn't use belongs to nothing: keep it from
    // being drawn at the scene's origin.
    let unused_label = auto_label
    if options["auto_selector"] { unused_label = burst_label }
    let unused_spot = T { name = label + "_unused_label" unused_label }
    unused_spot.set_rendered(false)
    if options["mode"] != null { set_mode(options.mode) }
    // options.selector_hidden: the selector starts hidden (not drawn). A
    // hand-held gun shows it while held (show_selector); a gun that never
    // places it (a turret's, a camera's) keeps it hidden, as an unplaced
    // selector still draws.
    if options["selector_hidden"] == true { mode_selector.set_rendered(false) }
    fn show_selector(shown: bool) { mode_selector.set_rendered(shown) }
    return { root = root completion = completion projectiles = projectiles animation = burst semi_animation = semi device_state = device_state use_start = use_start use_end = use_end flash = flash mode_selector = mode_selector set_mode = set_mode network = network show_selector = show_selector }
}

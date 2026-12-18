let BEATS_PER_SECOND = 2.0
// The NPC alternates PHASE_SECONDS of semi-auto and of burst fire. Each
// cycle it turns to the player (AIM_TURN_SECONDS), then pulls the trigger:
//   semi: one shot every SEMI_PERIOD_SECONDS, SEMI_POINTS if it lands
//   burst: BURST_HOLD_SECONDS bursts BURST_WAIT_SECONDS apart, BURST_POINTS per
//         landed shot at the pistol's burst cadence
// A shot lands if the player is still within SHOT_HALF_WIDTH of the aimed
// line (the NPC does not track during a burst).
let PHASE_SECONDS = 30.0
let AIM_TURN_SECONDS = 0.6
// The turn plus a beat before the trigger.
let AIM_SECONDS = AIM_TURN_SECONDS + 0.1
let SEMI_PERIOD_SECONDS = 5.0
// Semi fires on a keyframe shortly after the press; release after this.
let SEMI_HOLD_SECONDS = 0.3
let SEMI_POINTS = 1.0
let BURST_HOLD_SECONDS = 0.45 / 1.05
let BURST_WAIT_SECONDS = 6.0
let BURST_POINTS = 0.5
// machine_pistol's burst cadence.
let BURST_SHOT_SECONDS = (2.5 / 75.0) / 1.05 * 1.35
// mitten_antagonist's single shots: aim, fire, release, repeating every
// SINGLE_PERIOD_SECONDS. SINGLE_RATE scales the whole cycle; at 3 a shot
// leaves every ~0.42 s, above the pistol's semi interval (~0.19 s).
let SINGLE_RATE = 3.0
let SINGLE_PERIOD_SECONDS = (2.0 / 1.6) / SINGLE_RATE
let SINGLE_AIM_SECONDS = 0.4 / SINGLE_RATE
let SINGLE_HOLD_SECONDS = SEMI_HOLD_SECONDS / SINGLE_RATE
// Singles before switching to a burst; scaled so the semi stretch
// lasts as long as before.
let SINGLES_BEFORE_BURST = 5 * SINGLE_RATE
// A full-auto gun (its selector has Auto in place of Burst) instead fires
// strings of AUTO_STRINGS shots, each followed by its AUTO_PAUSES (s),
// round and round while fighting.
let AUTO_STRINGS = [10, 4, 6]
let AUTO_PAUSES = [1.5, 1.0, 2.0]
let AUTO_POINTS = BURST_POINTS

// Animation timers dispatch only at visual time.
export fn after_seconds(events, seconds, name) {
    let beats = seconds * BEATS_PER_SECOND
    return Animation.paused().length(beats) {
        Keyframe.at(0.0) {}
        Keyframe.at(beats) { emit_data(events, name) }
    }
}

export fn practice_combat(options) {
    let gun = options.gun
    // Combat activity state machine, timed by animations (no per-frame
    // script): each activity's timer emits a DataEvent when it ends and the
    // machine enters `next`:
    //   wait -> aim -> fire -> wait ...    (down while the NPC is dead)
    // Entering an activity performs its one action: aim turns to the player,
    // fire presses the trigger, leaving fire releases it. A looping 30 s
    // phase animation flips semi/burst; the flip applies when a wait begins,
    // never mid-burst.
    let combat = { activity = "down" next = "wait" mode = "semi" flip = false }
    let events = T {}
    let timers = { wait = null aim = null fire = null }
    timers.wait = {
        semi = after_seconds(events, SEMI_PERIOD_SECONDS - AIM_SECONDS - SEMI_HOLD_SECONDS, "WaitDone")
        burst = after_seconds(events, BURST_WAIT_SECONDS, "WaitDone")
    }
    timers.aim = after_seconds(events, AIM_SECONDS, "AimDone")
    timers.fire = { semi = after_seconds(events, SEMI_HOLD_SECONDS, "FireDone") }
    // A burst checks each shot at the pistol's cadence.
    let burst_beats = BURST_HOLD_SECONDS * BEATS_PER_SECOND
    let shot_beats = BURST_SHOT_SECONDS * BEATS_PER_SECOND
    let burst = Animation.paused().length(burst_beats) {
        Keyframe.at(0.0) {}
        for shot in range(2) {
            Keyframe.at((shot + 1) * shot_beats) { emit_data(events, "Shot") }
        }
        Keyframe.at(burst_beats) { emit_data(events, "FireDone") }
    }
    timers.fire.burst = burst
    let phase = Animation.looping().length(PHASE_SECONDS * BEATS_PER_SECOND) {
        Keyframe.at(0.0) {}
        // Just inside the loop: a keyframe on a looping clip's very end may
        // never fire.
        Keyframe.at(PHASE_SECONDS * BEATS_PER_SECOND - 0.05) { emit_data(events, "PhaseFlip") }
    }
    let timer_root = T {
        name = options.name + "_combat_timers"
        events timers.wait.semi timers.wait.burst timers.aim timers.fire.semi burst phase
    }
    fn check_shot() {
        if options["can_attack"] && !options.can_attack() { return }
        let points = SEMI_POINTS
        if combat.mode == "burst" { points = BURST_POINTS }
        if options.shot_lands(null) && options["on_player_hit"] { options.on_player_hit(points) }
    }
    fn stop_timers() {
        timers.wait.semi.pause()
        timers.wait.burst.pause()
        timers.aim.pause()
        timers.fire.semi.pause()
        timers.fire.burst.pause()
    }
    fn enter(activity) {
        if combat.activity == "fire" { gun.fire_end() }
        combat.activity = activity
        if activity == "wait" {
            if combat.flip {
                combat.flip = false
                if combat.mode == "semi" { combat.mode = "burst" } else { combat.mode = "semi" }
                gun.set_mode(combat.mode)
            }
            combat.next = "aim"
            timers.wait[combat.mode].play()
        }
        if activity == "aim" {
            options.aim(null)
            combat.next = "fire"
            timers.aim.play()
        }
        if activity == "fire" {
            gun.fire_start()
            combat.next = "wait"
            // The first shot leaves with the press; burst keyframes check the rest.
            check_shot()
            timers.fire[combat.mode].play()
        }
        if activity == "down" {
            stop_timers()
            combat.next = "wait"
        }
    }
    on(events, "DataEvent", fn(event) {
        if combat.activity == "down" { return }
        if event == "PhaseFlip" { combat.flip = true }
        if event == "Shot" && combat.activity == "fire" { check_shot() }
        if event == "WaitDone" || event == "AimDone" || event == "FireDone" { enter(combat.next) }
    })
    return { root = timer_root start = fn() { enter("wait") } stop = fn() { enter("down") } }
}

// Keyframes own the cadence. While the player is in sight (can_attack, whose
// line-of-sight ray is cast at most every 2 s) the NPC keeps turning to them
// each frame, also while walking somewhere else; each single shot's wind-up
// looks again. Fire never pauses while in sight: SINGLES_BEFORE_BURST single
// shots, a burst, then single shots again. A full-auto gun fires strings
// instead (AUTO_STRINGS, AUTO_PAUSES).
export fn mitten_antagonist(options) {
    let gun = options.gun
    let state = { phase = "down" aiming = false holding = false singles = 0 last_hit = null auto = 0 auto_shots = 0 }
    let events = T {}
    let first = after_seconds(events, 1.6, "OpeningReady")
    let singles = Animation.paused().length(SINGLE_PERIOD_SECONDS * BEATS_PER_SECOND) {
        Keyframe.at(0.0) { emit_data(events, "SingleAim") }
        Keyframe.at(SINGLE_AIM_SECONDS * BEATS_PER_SECOND) { emit_data(events, "SingleFire") }
        Keyframe.at((SINGLE_AIM_SECONDS + SINGLE_HOLD_SECONDS) * BEATS_PER_SECOND) { emit_data(events, "SingleDone") }
    }
    let burst = after_seconds(events, BURST_HOLD_SECONDS, "BurstDone")
    let retry = after_seconds(events, 0.25, "BurstReady")
    let reaction = after_seconds(events, 0.6, "ReactionReady")
    let auto_pauses = []
    for seconds in AUTO_PAUSES { auto_pauses.push(after_seconds(events, seconds, "AutoReady")) }
    let timers = T {
        name = options.name + "_combat_timers"
        events first singles burst retry reaction
        for pause in auto_pauses { pause }
    }
    fn full_auto() { return gun["full_auto"] != null && gun.full_auto() }

    fn allowed() {
        return (!options["player_alive"] || options.player_alive()) &&
            (!options["can_attack"] || options.can_attack())
    }
    fn set_aiming(active) {
        if state.aiming == active { return }
        state.aiming = active
        options.aiming(active)
    }
    fn release() {
        if !state.holding { return }
        gun.fire_end()
        state.holding = false
    }
    fn pull() {
        gun.fire_start()
        state.holding = true
    }
    fn begin_singles() {
        state.phase = "single"
        state.singles = 0
        gun.set_mode("semi")
        singles.loop_anim()
    }
    // The next string of the full-auto pattern; the shots are counted in
    // shot().
    fn begin_auto() {
        if !allowed() {
            state.phase = "wait"
            retry.play()
            return
        }
        state.phase = "auto"
        state.auto_shots = 0
        gun.set_mode("auto")
        set_aiming(true)
    }
    // Opening or reacting done: singles, or full-auto strings.
    fn open_fire() {
        if full_auto() { begin_auto() return }
        state.phase = "single"
        singles.loop_anim()
    }
    fn begin_burst() {
        if !allowed() {
            state.phase = "wait"
            retry.play()
            return
        }
        state.phase = "burst"
        set_aiming(true)
    }
    fn advance(dt) {
        if allowed() {
            options.aim(8.0 * dt, dt)
            if state.phase == "burst" && !state.holding {
                pull()
                burst.play()
            }
            if state.phase == "auto" && !state.holding { pull() }
            return
        }
        set_aiming(false)
        if state.phase == "auto" {
            // The string starts over once they're back in view.
            release()
            state.phase = "wait"
            retry.play()
        }
        if state.phase == "burst" {
            release()
            burst.pause()
            state.phase = "wait"
            retry.play()
        }
    }

    on(events, "DataEvent", fn(event) {
        if event == "ReactionReady" && state.phase == "reaction" {
            open_fire()
        } else if event == "OpeningReady" && state.phase == "opening" {
            open_fire()
        } else if event == "AutoReady" && state.phase == "auto_pause" {
            begin_auto()
        } else if event == "SingleAim" && state.phase == "single" {
            set_aiming(allowed())
        } else if event == "SingleFire" && state.phase == "single" {
            if state.aiming && allowed() { pull() }
        } else if event == "SingleDone" && state.phase == "single" {
            release()
            if state.singles >= SINGLES_BEFORE_BURST {
                singles.pause()
                gun.set_mode("burst")
                begin_burst()
            }
        } else if event == "BurstDone" && state.phase == "burst" {
            release()
            begin_singles()
        } else if event == "BurstReady" && state.phase == "wait" {
            if full_auto() { begin_auto() } else { begin_burst() }
        }
    })
    fn stop() {
        state.phase = "down"
        release()
        set_aiming(false)
        first.pause()
        singles.pause()
        burst.pause()
        retry.pause()
        reaction.pause()
        for pause in auto_pauses { pause.pause() }
    }
    fn start() {
        stop()
        state.phase = "opening"
        state.singles = 0
        state.last_hit = null
        gun.set_mode("semi")
        first.play()
    }
    fn shot(pose, mode) {
        if mode == "semi" && state.phase == "single" { state.singles = state.singles + 1 }
        if state.phase == "auto" {
            state.auto_shots = state.auto_shots + 1
            if state.auto_shots >= AUTO_STRINGS[state.auto] {
                release()
                state.phase = "auto_pause"
                auto_pauses[state.auto].play()
                state.auto = (state.auto + 1) % len(AUTO_STRINGS)
            }
        }
        state.last_hit = options.shot_lands(pose)
        if !state.last_hit || !options["on_player_hit"] { return }
        if options["player_alive"] && !options.player_alive() { return }
        let points = SEMI_POINTS
        if mode == "burst" { points = BURST_POINTS }
        if mode == "auto" { points = AUTO_POINTS }
        // A machine pistol's hits count MACHINE_PISTOL_HEALTH.
        if gun["health_scale"] != null { points = points * gun.health_scale() }
        options.on_player_hit(points)
        if options["on_landed_shot"] { options.on_landed_shot(pose) }
    }
    fn attacked() {
        if state.phase == "down" || state.phase == "reaction" || !allowed() { return }
        stop()
        state.phase = "reaction"
        state.singles = 0
        gun.set_mode("semi")
        set_aiming(true)
        reaction.play()
    }
    return { root = timers advance = advance start = start stop = stop shot = shot attacked = attacked
        last_hit = fn() { return state.last_hit } }
}

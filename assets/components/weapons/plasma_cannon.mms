// The plasma cannon: the mounted plasma gun on turrets (mountable_turret's
// gun = "plasma", the pickups' truck turrets) and surveillance cameras.
// It fires the same bolts as the hand-held plasma rifle
// (projectiles/plasma_bolt.mms), so a hit does the same health, shield and
// world damage; what differs is the gun around them: no hand grip and no
// charge to reload (fed from its mount), and it overheats far more slowly.
// Its own model is still the rifle's until the cannon gets one; mounts
// scale it up.
//
// Fired by use_start(user) and use_end(), from the mount's controls or an
// NPC's. The frame faces -Z with the barrel axis PLASMA_CANNON_AXIS above
// its origin.
import { f32, str } from "types"
import { plasma_rifle } from "./plasma_rifle.mms"

// The height of the barrel axis in the cannon's frame (the coil's centre).
export let PLASMA_CANNON_AXIS: f32 = 1.048425 * 0.085

// Overheats after 30 shots within 5 s: about 4.5 s of holding the trigger
// at full rate, against the rifle's 1.8 s.
let HEAT = { overheat_shots = 30 heat_window = 5.0 vent_seconds = 2.0 }
let TUNING_FIELDS = ["start_rate", "max_rate", "ramp_seconds", "ramp_shots", "overheat_shots", "heat_window", "vent_seconds"]

// options: socket and weapon_id (its impacts shared with the peer),
// can_fire(user), on_hit(hit), world_damage (false: hits only flash), and
// its firing and heat (start_rate, max_rate, ramp_seconds or ramp_shots,
// overheat_shots, heat_window, vent_seconds; HEAT and the rifle's rates by
// default). Returns { root (the gun frame), use_start, use_end, connect,
// disconnect, tune(options) }.
export fn plasma_cannon(label: str, options: any) -> any {
    let gun_options = { mounted = true }
    for field in ["socket", "weapon_id", "can_fire", "on_hit", "world_damage"] {
        if options[field] != null { gun_options[field] = options[field] }
    }
    for field in TUNING_FIELDS {
        if HEAT[field] != null { gun_options[field] = HEAT[field] }
        if options[field] != null { gun_options[field] = options[field] }
    }
    return plasma_rifle(label, gun_options)
}

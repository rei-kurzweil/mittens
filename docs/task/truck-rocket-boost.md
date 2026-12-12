# Truck rocket boost: STA rounds on the doors, boost and short flight

Status: hypothetical design, 2026-12-12. Nothing implemented. Related:
`non-tracked-locomotion-actions-and-vehicle-behaviors.md` (vehicle input
actions), `mitten-rocket-launcher-equipment.md`, `sakura-twilight-vehicle-ramp.md`.

## Idea

The pickup takes leg-rocket rounds the way a player's thighs do. With two
rounds in, it gets a faster mode, and a double tap of the jump/boost action
fires them for a short boosted hop. The truck stays a wheeled vehicle: it
keeps wheel contact almost all the time, and clearing a jump still takes run-up
speed. The rockets only add a little thrust in the air and help it hold its
attitude.

## How it works today (for reference)

- **Rounds:** `sta_rocket_ammo(name, fast)`
  (`assets/components/projectiles/sta_rocket_ammo.mms`) is a grabbable with an
  `sta_rocket_ammo_zone` probe, `equipment_kind = "rocket"` and its own `fuel`.
  Flying drains that fuel; a round is consumed only when it's loaded into a
  launcher (`claim_sta_round`) or detonates (9 HP).
- **Players:** thigh slots are drop zones
  (`characters/avatar_equipment.mms`, `place_in_slot`, one item per kind).
  `require_leg_rockets_for_flight` (`characters/rocket_flight_equipment.mms`)
  allows flight only with a round on each thigh, and burns fuel while flying
  (`rocket_fuel.mms`: 16.6 s of travel, 4.6 s to refill, 0.625x speed when
  empty). Fast (silver) rounds add +0.25 flight speed each.
- **Double tap:** in Rust, `src/engine/ecs/system/input_xr_flying.rs`. Right
  B pressed twice within 0.25 s toggles flight, which swaps in
  `GravityMode::Off` under the Velocity. A single B press on the ground is a
  5.51 m/s jump. Flight moves by direct translation
  (`input_xr_gamepad_system.rs`), not forces. It's XR-only; desktop has no
  flight.
- **NPCs:** `npc_mitten/rockets.mms`. With both rounds, the NPC moves 1.6x
  faster. Getting hit can trigger a scripted evade, which turns off gravity
  and locomotion and runs climb, hover and descend states with
  `update_transform`.
- **Truck:** `vehicles/pickup_truck.mms` `set_control_input({ throttle,
  steering, brake })` passes the input to `Acceleration.drive()`. The motion
  itself is in `src/engine/ecs/system/velocity_drive.rs`: 16 m/s² of throttle,
  45 m/s² of braking, and steering yaw scaled by speed. There are no per-wheel
  rays; contact is one `support_normal_world` while `grounded`. Throttle and
  brake only act while grounded, so there's **no air control and no boost
  hook**. The only outside pushes are `Blastable` and
  `motion.translate`/`rotate`. Bed cargo is `pickup_bed_cargo_zone`
  (`receive_drops`, synced through `shared_mounts`).

## Proposal

### 1. Door slots (MMS only)
- Two `Zone.sphere(...).receive_drops(...)` slots on the chassis, outside
  each cab door, built like a thigh slot. Each takes one rocket round
  (`equipment_kind == "rocket"`) and aligns it along the body's +Z, with the
  exhaust facing the tailgate.
- Mount rounds over `shared_mounts` as bed cargo does, so peers see them.
- `pickup.rockets()` returns the mounted rounds: unclaimed rounds that still
  have their probe, the same check `rocket_flight_equipment` uses.
- Raiders could load them: `mitten_rocket_supply` already walks NPCs to a
  cabinet. Later, a driver might fetch rounds before a trip.

### 2. Boost mode (two rounds)
- With both rounds in: a higher top speed (for example 1.4x) and more
  throttle acceleration while the boost action is held. Boosting burns fuel
  from the rounds with the same `rocket_fuel` model, and the exhaust plays
  `activate("thrust")`.
- This needs one engine hook: a **drive boost scale** on
  `Acceleration.drive()`, for example `set_drive({ ..., boost })`, that scales
  max speed and throttle acceleration. Without it, MMS would have to push
  through `motion.translate` every frame, which fights the drive's speed
  clamp.

### 3. Double-tap: generalized "flight" for vehicles
- Generalize the double tap: move detection out of `input_xr_flying.rs` into
  a non-tracked action, `action("boost").double_tap()`, as a stage of the
  non-tracked locomotion proposal. Then a desktop key (Space twice), an XR
  button or a script can all trigger it, and a player and a vehicle can bind
  the same action to different behaviours:
  - player: toggle flight (today's behaviour);
  - wheeled vehicle: a **rocket hop**.
- **Rocket hop:** a short impulse (forward and a little up) plus air control
  for at most about 1 s:
  - Reduced gravity, for example 0.6 g, not off.
  - A capped forward push.
  - Steering yaw at a small fraction of ground steering.
  - Pitch and roll eased back toward level, so it lands on its wheels.
  - Fuel use per hop. The hop ends early when fuel runs out or the wheels
    touch down.
- **Momentum rule:** the hop adds at most about 2 m/s to vertical speed and
  a capped amount to forward speed. A gap is cleared only if the truck was
  already near ramp speed. Tuning target: the twilight ramp
  (`sakura-twilight-vehicle-ramp.md`) is clearable at full run-up with a hop,
  and not from a standing start.
- **Hover mode** (later, optional): hold after the double tap to keep the
  body at a set ride height over the support normal. Leave it out until the
  hop feels right.

### 4. Engine pieces this needs
- `velocity_drive.rs`: a boost scale, and an airborne branch where a small
  steering and pitch/roll leveling torque apply while `!grounded` and an
  "air control" flag is set. That flag is on only during a hop.
- A gravity scale on the truck's Velocity during the hop. The temporary
  `GravityComponent` swap used by player flight may be reusable.
- An impulse API on the drive or Velocity, `apply_impulse(world_vec)`, if
  `motion.translate` turns out not to be an impulse in practice. Check it.
- Network: the hop and boost state ride the existing truck pose sync. Only
  the round mounts and the exhaust state need events.

## Slices
1. Door slots and `pickup.rockets()`, with exhaust shown while mounted. MMS
   only.
2. Drive boost scale, and the boost action while two rounds are mounted.
   Rust plus MMS; test the drive's top speed with and without boost.
3. Double-tap action generalized, with desktop parity for player flight.
4. Rocket hop: impulse, air control, reduced gravity. Tests: a hop from rest
   doesn't clear a 4 m gap; a hop at ramp speed does; the truck lands level
   within a set angle.
5. NPC drivers use boost on straights, and load rounds on the way to the
   truck.

## Validation
- Rust unit tests in the velocity drive tests: boost top speed, airborne
  steering only while the flag is set, and leveling toward the support or up
  vector.
- Radio Morning by hand: boost along the road, then hop the ramp with and
  without a run-up, on the Focus 3 and on desktop.
- Profile: the boost and hop add no per-frame allocations. Fuel ticks only
  while active, as `rocket_flight_equipment` does.

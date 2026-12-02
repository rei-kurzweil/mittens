# Plasma rifle and plasma bolts

Date: 2026-12-02

Status: work in progress, not yet run. Until `assets/models/plasma_rifle.glb`
lands the rifle is the machine pistol model plus a white anime-shaded top
cover, a barrel wound with a glowing translucent coil, and a gaussian glow
round the coil. Interceptor (and interceptor-glow) has one on a stand beside
the rack launcher; a bolt also hurts a Mitten within 0.8 m of its hit.

## What exists

- `projectiles/plasma_bolt.mms`: `launch_plasma_bolt(spec)`. Native motion
  (12 m/s, accelerating at 70 m/s² to 48 m/s, 3 s life). 12 additive gaussian
  splats sharing one material: a round white front, a round light cyan one,
  then ten translucent cyan streaks offset across the flight line, each
  trailing by its own lag times the current speed and stretching with it.
  The fixed speed curve makes the trail a function of time since launch: a
  clip keyframes every splat each 50 ms for the first 0.5 s and a linear
  Transition per splat tweens between them (no per-frame MMS). Only the front
  has a hit sensor (`ProjectileImpact`); a hit removes the whole bolt, deals
  `PLASMA_DAMAGE` (4.0; a pistol shot is 3.0) within 0.45 m and plays a pooled
  cyan `glow_burst`.
- `weapons/plasma_rifle.mms`: `plasma_rifle(label, options)`, a hand-held
  grip like the STA launcher's, fully automatic at 7 bolts/s while the trigger (Space on desktop) is held,
  first shot true then a 1-2.6 degree scatter cone that resets on release,
  unlimited charge. With a socket the grip and impacts are
  shared; the peer sees hits, not the bolt's flight.

- `weapons/plasma_muzzle_flash.mms`: `plasma_muzzle_flash(options)`, the
  plasma flash (white-cyan pop, short cyan cone, 5-6 ring rays, 0.1 s, glow
  splats on shared materials). `scale` sizes it for a vehicle-mounted plasma
  cannon (not built yet; the turret still carries the rocket launcher).

## To place one

Add it beside the other weapons, bind its pointers and connect it like the
launchers, and forward input: `ship_input_controller(..., [launcher.grip, rifle.grip], ...)`.
Tune `MODEL_*` and `MUZZLE` in `plasma_rifle.mms` to the model.

## Later

- A splat-cloud component (per-particle seeds, offsets computed in the splat
  vertex stage from time and parameters) once there are more particle users,
  so trails cost no per-splat transforms.
- Recycling bolts instead of building each one; remote bolt visuals; a charge
  or heat limit.

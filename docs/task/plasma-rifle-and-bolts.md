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
  `PLASMA_DAMAGE` (4.0; a pistol shot is 3.0) and plays a pooled cyan
  `glow_burst`. The world damage is a dent: `Damage.at(...).dent(normal,
  0.08)` cuts a sphere squashed to 0.08 m along the surface normal (from
  the splash frame) and 0.45 m across it, where pistols and rockets cut
  round holes. `PLASMA_HEALTH` (0.5 of 10) and `PLASMA_SHIELD` (20 of 100)
  are what any plasma gun's bolt does to players and Mittens; every
  `plasma_hit` imports them.
- `weapons/plasma_rifle.mms`: `plasma_rifle(label, options)`, a hand-held
  grip like the STA launcher's. Fully automatic while the trigger (Space on
  desktop) is held, spinning up from 4.9 to 7 bolts/s over six shots; the
  first shot of a burst goes true, later ones scatter in a 1-2.6 degree cone
  that resets on release. 12 shots within 2 s overheat it: it vents for 2 s
  and can't fire. It holds 200 shots (counter on the cover's back, synced
  with the grab like pistol ammo). With a socket the grip and impacts are
  shared; the peer sees hits, not the bolt's flight. `mounted` builds it
  without the hand grip (turrets), `npc` returns the machine pistol's NPC
  interface for `mitten_weapon_slot`, `unlimited` drops the count.
- `projectiles/plasma_explosion.mms`: the impact. A white-cyan pop, a ring
  of thick cyan streaks flat across the surface and a fan of longer streaks
  sprayed onward along the bolt's direction, lifted 16 degrees off the
  surface; pooled (6). The splash frame (normal and heading along the
  surface) rides the rifle's oriented shared_impact to the peer.
- `weapons/plasma_rifle_overheated.mms`: the venting effect, four diagonal
  vents (up and down on both sides) puffing blue, white and pink gaussian
  streaks out of sync; `scale` and `vents` for a larger gun.
- `weapons/plasma_rifle_ammo.mms`: a plasma cell, for now the bullet
  magazine model with a blue glow about twice its width and a small
  near-white one over the opening. Pushed into the handle it refills to 200.
  Magazines carry `ammo_kind`, so cells and bullet magazines don't swap.
- `weapons/plasma_muzzle_flash.mms`: `plasma_muzzle_flash(options)`, the
  plasma flash (white-cyan pop, short cyan cone, 5-6 ring rays, 0.1 s, glow
  splats on shared materials). `scale` sizes it for larger guns.
- `weapons/plasma_cannon.mms`: `plasma_cannon(label, options)`, the mounted
  gun: the rifle without its grip or charge, overheating after 30 shots in
  5 s. `mountable_turret.mms` takes `gun = "plasma"` (the cannon at 1.6x);
  Sakura's and Minimal Town's truck turrets use it, and surveillance
  cameras' plasma guns.
- `practice_target` takes `weapon = "plasma"`; every other Mitten in the
  Interceptor and Sakura squads carries one. Each bolt reports its pose to
  the combat controller's shot check as a pistol shot does (hitscan at the
  moment of firing). Peers still see a puppet fire pistol shots.
- Squads take bolt hits through `plasma_hit(point)` (`PLASMA_HEALTH` within
  0.8 m, or `PLASMA_SHIELD` off a charged shield); a client reports its hits
  on puppets with `area_hit`.

## To place one

Add it beside the other weapons, bind its pointers and connect it like the
launchers, and forward input: `ship_input_controller(..., [launcher.grip, rifle.grip], ...)`.
Tune `MODEL_*` and `MUZZLE` in `plasma_rifle.mms` to the model.

## Later

- A splat-cloud component (per-particle seeds, offsets computed in the splat
  vertex stage from time and parameters) once there are more particle users,
  so trails cost no per-splat transforms.
- Recycling bolts instead of building each one; remote bolt visuals
  (including NPC puppets' plasma shots on the peer).
- NPC bolts land as hitscan when fired; they could land on impact instead.
- Plasma damage to players (bolt hits only reach Mittens and the world).

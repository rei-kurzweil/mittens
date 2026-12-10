# Mountable turret

Date: 2026-12-01

Status: first slice written, not yet built or run.
`assets/components/mountable_turret.mms`; on the gold pickup's bed in
`examples/sakura-twilight-simpler.mms`.

## What exists

- `mountable_turret(label, options)`: a 1.1 m standing disc, a 1.25 m post at
  one end, and a mount on two `TOP.hinge`s (yaw on the post, ±115°; pitch in
  the yoke, -17° to +40°) carrying an STA rocket launcher, two handles and a
  plate under the gun. The gun fires along -Z over the post.
- `turret_footing(label)`: an octagon of two static boxes so riders stand on
  the disc. On the truck it joins the bed's collision context through the new
  `pickup_truck` option `bed_footing`.
- `sta_ammo_pile(label, fast_count, red_count)`: loose STA rounds in a
  pyramid (5, 3, 1).
- `sakura_pickup_fleet` takes `options.bed_cargo(vehicle_id)`, called on every
  spawn; its `connect`/`disconnect` follow the truck's channel group, so a
  respawned truck gets a fresh turret on fresh channels
  (`arena.pickup.<id>[.life.N].turret.{yaw,pitch,breech,launcher}`).
- The Sakura truck: turret centred 0.52 m behind the cargo mount, gun over
  the tailgate; 6 silver and 3 red rounds at the bed's front right.
  `ship_input_controller`'s extra-tools hook forwards triggers (Space on
  desktop) to the current turret.

- `gun = "machine"`: a machine gun, the machine pistol's laser on full
  auto (10 shots/s, fed from the mount, never empty) under the pistol model
  at 1.8 times hand size, still on the original `machine_pistol.wav`. Radio
  Morning's truck carries one (`radio_tower_scene.mms`'s `truck_cargo`); its
  hits count against players and raiders as pistol hits.

## Controls and limits

- One grab drives one hinge (`hinge_for_target` stops at the nearest), so the
  handles traverse and the plate elevates; there is no two-axis grip yet. A
  two-axis grip (one grab solving yaw then pitch) is the natural follow-up.
- Fire with a trigger on a hand holding a handle.
- Network: each hinge publishes while this peer holds one of its grips and
  receives otherwise; impacts are shared as for hand-held launchers. The
  chambered round and the loose rounds are local (as with the ammo cabinets),
  so a peer may see a stale chamber, and the rocket's flight is only seen by
  its shooter.
- A grab inside the truck may also reach the cab seats' `on_grip` mounting if
  the rider's head is in a door's entry zone; the turret stands at the rear,
  away from them.
- Rounds taken out of the bed persist across a truck respawn, and the new
  truck brings nine more.

## Validation

- Stand on the disc in the bed while the truck drives; traverse with the
  handles, elevate with the plate, open the breech, load a round from the
  pile and fire.
- Two peers: the other sees yaw, pitch and the breech follow; after a respawn
  both turrets still sync.

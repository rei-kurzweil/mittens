# Pistol magazines, thigh loadout and shootable rounds

Date: 2026-12-01

Status: first slice written, not yet built or run. The magazine model
`assets/models/bullet_ammo.glb` is not in the repository yet.

## What exists

- `bullet_magazine(name)` (`assets/components/weapons/bullet_magazine.mms`):
  a grabbable magazine of 128 rounds. Its top probe entering a machine
  pistol's magazine well (a zone in the grip, `magazine_well_position` in
  `ship_machine_pistol.mms`) refills the pistol to 128 and removes the
  magazine. Pistols now accept up to 128 even if they started with fewer
  (the Sakura pistols start with 96); a shared pistol's new count goes to
  its peer through the shared stock, and a pending restock is cancelled.
- Thigh slots (`avatar_equipment.mms`) hold one item of each
  `equipment_kind`: a weapon (pistol or launcher grip, kept at its release
  pose), a rocket booster and a magazine (both snapped to the slot; the
  magazine sits `thigh_offset` beside the rocket).
- STA rounds are inert until first grabbed, worn in an equipment slot or
  burned as a booster, and live from then on (even when put back down), so
  stored ammo never goes up. A live round has an `Integrity` of 9.0, so three
  single pistol shots (3.0 each; 2.0 in bursts) set one off: the round is removed and blows up with
  `rocket_blast` at `sta_rocket_damage(fast)` (9.6 for both colours today).
  `on_sta_round_detonated(callback(point, fast))` lets a scene add its splash
  rules; the Sakura scene applies player and squad rocket splash.
- `sta_ammo_cabinet(label, { shelves, fast })`; the Sakura scene replaces each
  cabinet with a red and a silver two-shelf cabinet side by side, and puts a
  spare magazine in front of each rack pistol.

## Limits and tuning

- Model placement is a guess until the GLB lands: `model_position`,
  `model_rotation`, `model_scale` and `thigh_offset` in
  `bullet_magazine.mms`, and `magazine_well_position` in the pistol.
- Any `Damage` counts toward a live round's integrity, so a blast within
  3 m (including another round's) sets off every live round in reach, such
  as a player's thigh boosters. Untouched stored rounds are unaffected.
- Arming syncs by round name over `share_sta_round_arming(socket)` (a
  reliable event channel, `network/shared_events.mms`); a peer that connects
  later receives every name armed so far. Round names must be unique in the
  scene (the truck's pile is named per truck life). Rounds themselves are
  still local, so a handled round may sit in different places on the two
  machines.
- Rounds and magazines are local to each peer. Pistol hits are shared, so
  a live round goes up on each machine where a hit reaches its local copy;
  where the copies sit apart (one was carried off, or worn by the other
  player), only the machine whose copy was hit sets it off. Chambered and
  flying rockets don't take damage.
- Magazines aren't shared items yet: each peer has its own on the racks.

## Validation

- Insert a magazine into a held pistol with a few rounds left: the count
  shows 128 and the magazine is gone; the peer sees 128 after a shot.
- Wear a pistol, a rocket and a magazine on each thigh; a second item of a
  kind is refused.
- Shoot a cabinet round: nothing. Pick it up, put it down and shoot it three
  times: one explosion with rocket splash.

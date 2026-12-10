# NPC Mitten weapon loadouts and switching

Date: 2026-12-09
Status: tracker. The full-auto pattern and the hand reach are in, unbuilt
here (below). The loadouts and switching are not started.

Part of [the Subway Station raiders](subway-npc-raiders.md) and Radio
Morning's raiders ([radio-tower-station.md](radio-tower-station.md)).

## Outcome

Raiders spawn with a loadout instead of one plasma rifle each. They put
weapons on their thighs and take them back off, switching between them.

| Raider | In hand | Holstered | Legs |
| --- | --- | --- | --- |
| First, fourth | plasma rifle | none | leg rockets |
| Second | full-auto machine pistol (heat sink, 192 rounds) | none | leg rockets |
| Third (the truck's driver) | STA rocket launcher | machine pistol in burst mode, left thigh | leg rockets |

The hand weapons cycle plasma rifle, machine gun, rocket launcher
(2026-12-09). They're in `subway_mitten_raiders`'s `default_weapon`, for
both the Subway Station and Radio Morning (unbuilt here). The launcher slot
carries a burst machine pistol until NPC launchers exist
([mitten-rocket-launcher-equipment.md](mitten-rocket-launcher-equipment.md)).
The holstered pistol needs slice 1 below.

The holstered pistol and the left leg rocket share the left thigh: a thigh
slot takes one item of each `equipment_kind` ("weapon", "rocket",
"magazine"; `avatar_equipment.mms`).

## What exists

- `practice_target` (`target_practice.mms`) builds one gun from
  `options.weapon` ("pistol" or "plasma") and hands it to
  `mitten_weapon_slot` (`mitten_equipment.mms`) as `combat.gun`. Rearming
  (`mitten_armory`) only replaces that one gun.
- `mitten_antagonist` (`target_combat.mms`) alternates single shots and
  bursts with `gun.set_mode("semi" | "burst")`.
- NPC Mitten models have the thigh slots. Leg rockets go on them with
  `mount_equipment`, a script reparent, with no grab involved.
- Every weapon's grip has `equipment_kind = "weapon"`. Players holster
  weapons on their thighs by dropping them into the slot zone.
- `ship_machine_pistol({ full_auto = true })` has an Auto selector in place
  of Burst. Its 192 rounds override the NPC's `ammunition = 128`.
- Raiders' shots on the other player's machine are drawn by
  `subway_mitten_raiders`'s `shot_effect`, which always launches a plasma
  bolt.

## Blockers

1. **One gun per NPC.** `combat.gun` is a single `mitten_weapon_slot`. A
   loadout needs a primary and a holstered weapon, and the slot needs
   `equip` and `disarm` without the rearm walk. Rearming after a player takes
   the gun should draw the holstered one first.
2. ~~No full-auto combat.~~ Done (unbuilt here): with a full-auto gun
   (`gun.full_auto()`, from the pistol's `full_auto` through
   `mitten_weapon_slot`), `mitten_antagonist` fires strings of 10, 4 and 6
   shots. After each string it pauses 1.5 s, 1 s and 2 s, and repeats while
   fighting. It counts shots as they leave; points per landed shot are the
   burst's. Losing sight stops the string, and the next one starts once the
   target is back. `practice_target({ weapon = "auto_pistol" })` builds that
   gun. Tested in `npc_combat_tests.rs`.
3. **Holstering and drawing.** Use `mount_equipment(model,
   "equipment_left_thigh", grip)` to holster, and reparent onto the hand's
   gun mount to draw. Check:
   - that the grip's slot pose (`align_to_equipment_slot`,
     `equipment_offset`) sits beside the leg rocket, not through it;
   - that scripted fire is unbound while holstered (`set_scripted_fire(null,
     null)`), so a holstered gun never fires;
   - whether players may grab a holstered NPC gun. NPC guns lose their
     grabbables without an armory today.
4. **When to switch.** Rules to decide, for example:
   - the primary is empty: draw the secondary rather than walking for ammo;
   - the plasma rifle overheats: draw the pistol while it vents;
   - close range: full auto; farther: burst.

   Switches are timed with `after_seconds` (no per-frame polling). The NPC
   doesn't fire during the switch.
5. ~~No reach animation.~~ Built as `characters/held_item_equipping.mms`
   (unbuilt here): `reach(hand, hip, at_hip, done)` moves an IK hand target
   down to a point by its hip and back to where it started:
   - 0.35 s down, 0.1 s at the hip, 0.35 s up, with ease-in-out;
   - `at_hip()` swaps the item, `done()` ends the reach;
   - `busy()` and `cancel()`.

   Animation clips can't take a target at play time: keyframes fix their
   actions when the clip is built. So the reach is two `trs` changes tweened
   by a `Transition`, which is attached only for the reach so aiming isn't
   smoothed otherwise. Timers run on the animation clock, with no per-frame
   script.

   Still to wire up:
   - the caller stops aiming and firing while `busy()`;
   - the hip point comes from the thigh slot's anchor, in the hand target's
     parent space;
   - the Lumae avatar is untested.

   Tested in `npc_combat_tests.rs`.
6. **Replication.** Each raider's link needs:
   - its weapon kinds;
   - a switch event, so the puppet shows which gun is in hand and which is
     on the thigh;
   - the shot effect per kind: plasma bolts, or the pistol's beam and voice.

   Tied to [the npc_replication split](npc-replication-module-split.md).
   Client puppets also still show starter leg rockets.
7. ~~Loadout per slot~~, hand weapon only: `default_weapon(i)` is applied
   on every spawn, so respawns keep it. Each link replays its raider's shots
   as plasma bolts or pistol beams. The holstered weapon is still to do.
8. **NPC rocket launchers.** They aren't built, so the third raider holds a
   burst pistol in their place. See
   [mitten-rocket-launcher-equipment.md](mitten-rocket-launcher-equipment.md).
9. **Damage per weapon.** Landing shots reach players through
   `on_player_hit(points)`. Check that the points match the weapon (plasma,
   burst, auto) and that turret hits still count.
10. **File size.** `target_practice.mms` is about 1,500 lines. Its split is
   proposed in [npc-mitten-squads.md](npc-mitten-squads.md). The loadout and
   switching belong in the proposed NPC equipment module, with movement left
   alone. Do the split first, or with slice 1.

## Proposed slices

1. A loadout of a primary and an optional holstered weapon:
   - `options.loadout = { hand, holster: { slot, weapon } }`;
   - the holstered gun is mounted on spawn;
   - the full-auto combat pattern;
   - the raiders' per-slot table.

   Host only, with puppets unchanged.
2. Switching: draw the holstered gun when the primary is empty, taken or
   overheated, then holster it again once the primary is ready. Timed with no
   per-frame cost.
3. Replication: weapon kinds and switch events on the link, and per-kind
   puppet visuals and shot effects.
4. Use the reach (`held_item_equipping`) for drawing and holstering, with
   aiming paused while it plays.

## Questions

- "Rocket and plasma rifle or rocket and machine pistol": is "rocket" the
  leg rockets (already fetched from the cabinet), or an STA launcher?
  Launchers for NPCs are their own proposal
  ([mitten-rocket-launcher-equipment.md](mitten-rocket-launcher-equipment.md))
  and aren't built.
- Which of the other raiders get the rifle and which the pistol: alternate
  by slot, or random per life?
- With four raiders, does the fourth follow the others' pattern?
- Should players be able to take a raider's holstered pistol?

## Validation

- Headless:
  - the third raider spawns with the full-auto pistol in hand and the burst
    pistol on the left thigh, beside its left leg rocket;
  - the others spawn with one weapon each;
  - a holstered gun never fires;
  - an empty primary leads to drawing the secondary, which fires;
  - the loadout is re-applied on respawn;
  - full auto fires strings at 8 shots a second.
- Multiplayer: the puppet shows the switch once, with the right shot
  effects.
- Profile with `MITTENS_PROFILE=1` (`npc.tick`, `raiders.retarget`):
  switching adds no per-frame cost.

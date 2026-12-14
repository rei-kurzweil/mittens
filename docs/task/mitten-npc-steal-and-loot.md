# Mitten NPCs steal gear; players loot only the downed

Rules for every Mitten NPC (`npc_mitten/`), Radio Morning's raiders first.

## Rules (decided)

- **Stealing.** A living NPC that is close to the player (TAKE_REACH,
  0.9 m), on the ground (not in rocket flight), while the player isn't
  flying (`player.flying()`), tries to take one thing from the player:
  1. the weapon in the player's hand, else
  2. a weapon worn in an equipment slot (back, wrists), else
  3. a leg rocket round from a thigh slot.
  Armed NPCs steal too: an NPC that takes a gun while holding one keeps
  its own as a **spare** (worn in a slot), and switches to it when the
  stolen one runs dry. A stolen rocket round goes into the NPC's own empty
  thigh slot (it already flies on a pair), or is carried if both are full.
- **Feedback.** Each theft staggers the player: pulled to bend over
  slightly (the item yanked toward the NPC) or pushed to bend backward, a
  fraction of a second each way, and a sound; controls stay with the
  player. It's one `tilt_impulse` on the player's avatar, forward when
  pulled toward the NPC, backward when pushed
  (docs/task/avatar-torso-tilt.md). That pitch bends the body only; the
  head and view stay put (avatar-torso-tilt.md, Body and head).
- **Looting.** The player can take an NPC's weapons and rounds only while
  it is down: dead, stunned, or waiting to respawn. Its gear stays on the
  body; grabbing a gun or round off it takes it. Anything not taken goes
  back with the NPC when it gets up or respawns.
- **Scope.** All Mitten NPCs, so every scene behaves the same
  (interceptor range, truck-bed demo, Subway Station, Radio Tower).

## What exists

- `npc_mitten/rearm.mms`: with an armory (`mitten_armory`), an NPC with
  no gun walks to the nearest loaded weapon, else chases the player and
  takes theirs at TAKE_REACH (`take_from_player`). No flight checks, and an
  armed NPC never tries.
- `mitten_weapon_slot` (`mitten_equipment.mms`): with an armory, the NPC's
  gun gets a grab target; grabbing it takes the gun at any time, alive or
  not. Without one the grabbables are removed.
- Radio Morning's raiders (`subway_mitten_raiders.mms`) get no armory: their
  guns can't be grabbed and they never chase.
- Radio Tower's guns are networked (`socket`), and `take_from_player`
  refuses networked grips ("Shared (networked) grips aren't supported
  yet"), so even solo the snatch can't work there today.
- Worn equipment: `avatar_equipment.mms` slots (`equipment_left_thigh`,
  `_right_thigh`, `_back`, `_head`, `_left_wrist`, `_right_wrist`);
  items carry `worn_slot`, `EquipmentAdded:` / `EquipmentRemoved:` events.
- Flight: `player.flying()` (rooftop_player); the NPC's rocket flight is
  `flight.phase` in `npc_mitten/rockets.mms` (activity.flying).

## Slices, boundaries and what each touches

All of this is MMS (the NPC, equipment and weapon scripts) except the
networking of slice 3's gear, which uses the existing script-level links.
The stagger is the torso tilt channel (docs/task/avatar-torso-tilt.md T1),
so slice 1 needs T1 first, or ships with the stagger as a no-op until it
lands.

### S1. Rules for every Mitten NPC (unnetworked guns)

- `characters/npc_mitten/rearm.mms`: the steal check (replacing today's
  unarmed-only chase): reach, both grounded, the first stealable item.
  Rides the NPC's quarter-second decision, not a frame tick; Profile mark
  `npc.steal`.
- `characters/npc_mitten/combat.mms` and `mitten_equipment.mms`
  (`mitten_weapon_slot`): a spare gun slot, switching when the stolen gun
  runs dry; the gun's grab target exists only while the NPC is down
  (added on death or stun, removed on getting up) instead of always.
- `characters/npc_mitten/rockets.mms`, `mitten_leg_rockets.mms`: a stolen
  round goes into an empty thigh slot.
- `characters/npc_mitten/health.mms`: down / up hooks for the grab
  targets (it already knows death, stun and respawn).
- `characters/avatar_equipment.mms`: take an item out of a player's slot
  for an NPC (clears `worn_slot`, emits `EquipmentRemoved:`).
- `characters/rooftop_player.mms`: `flying()` already exists; the stagger
  calls the avatar's `tilt_impulse` (T1) through `options.on_stolen`.
- Weapons (`weapons/ship_machine_pistol.mms`, `plasma_rifle.mms`,
  `shared_sta_launcher.mms`): `take_from_player` already exists for
  unnetworked grips; the launcher needs one.
- Scenes that already pass an armory (interceptor range, truck-bed demo,
  `examples/subway-station.mms`): no changes beyond what the rules imply.
- Not in S1: Radio Tower (its guns are networked), networking.

### S2. Radio Morning raiders

- `towns/subway_mitten_raiders.mms`: pass an armory (Radio Tower's guns,
  `radio_tower_armory.mms`, plus the raiders' own) and the player's
  `flying()` and stagger hook; keep the down-only grab targets.
- `radio_tower_scene.mms`: hand the armory and player hooks to the raiders.
- Depends on S1. Stealing networked guns waits for S3 (until then a raider
  only steals worn rounds that aren't shared, if any).

### S3. Networked steals and looting

- The weapons' shared grips (`ship_machine_pistol.mms`, `plasma_rifle.mms`,
  `shared_sta_launcher.mms`) and `network/shared_grabbable.mms` (rounds): a
  "taken by NPC n" message that releases the item from its holder on both
  machines and attaches it to the raider; `take_from_player` stops
  refusing shared grips.
- `network/npc_replication.mms`: the peer's puppet shows the stolen item
  (and its spare); looting a downed raider's gear is an ordinary networked
  grab. That file has a split ticket
  (docs/task/npc-replication-module-split.md): new code in a new module.
- Depends on S2.

## Validation

- Walking up to a raider on foot: it takes the gun in hand (stagger),
  then the next time a worn gun, then a rocket round.
- Flying, or the raider flying: no theft.
- A living raider's gun can't be grabbed; a downed one's can, and it
  leaves the raider unarmed when it gets up.
- An NPC that stole a gun and emptied it switches to its spare.
- Two players: a theft from either shows on both; looting syncs.
- Stagger: the avatar bends over (or back) and straightens in under a
  second, the head and view stay put, the body mode stays vertical, and a
  horizontal (hands and knees) player isn't tilted.
- No new per-frame work per NPC (the steal check rides the quarter-second
  decision tick); Profile marks around it (`npc.steal`).

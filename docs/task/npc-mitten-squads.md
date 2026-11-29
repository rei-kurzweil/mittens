# Task: NPC Mitten squads in Sakura Twilight Simpler

Date: 2026-11-29

Status: planning. Nothing implemented yet.

Bring Sakura Twilight Simpler's NPC Mittens up to interceptor's behavior
(armory, patrol, cover, leg rockets, multiple NPCs, host-authoritative
replication). Then add per-scene strategies and a group coordinator. The
truck, base-assault and building-invasion work is Sakura-only. The shared
pieces (weapon carrying, launcher use, strategy hooks) live in the common
components, so interceptor can use them later.

## Goals

From the request:

1. Sakura's NPCs work as interceptor's do: they fetch weapons when out of
   ammo, use rockets when there are no pistols, and stay synchronized for a
   peer where the engine supports it.
2. The Add pedestal adds one Mitten per press, up to 4 alive; Remove takes
   one away (decided: "One per press, max 4").
3. Sakura's remote avatar isn't rendered until a peer joins.
4. Weapons move between NPC hands and racks through shared mounts, so both
   peers see them (decided: "Sync via shared mounts").
5. With no loaded pistol, an NPC fires rockets from a launcher as a weapon
   (decided: "Fire rockets as a weapon", not leg rockets). It reloads from
   an STA cabinet.
6. Scenes can inject behaviors and priorities into NPCs, for example a
   strategy change after one or two reloads.
7. Sakura strategies:
   - invade the building across from the NPC's spawn, by the stairs
     (path finding) or by jumping off the roof if that's easier;
   - a group coordinator judges the best strategy for the squad (co-op:
     there can be several human players):
     - with at least 2 Mittens, or 1 that has emptied 2 magazines and is
       ready to change strategy, one goes to wherever the truck is, takes
       the driver's seat, circles the players' base and shoots at it;
     - with 3 Mittens and one considering a new strategy while another
       already drives, it jumps into the truck bed as an extra gunner.

## What exists

- **interceptor_range.mms**
  - `NPC_MAX` slots, each with its own `shared_npc` link.
  - Add/Remove pedestals. A client asks the host through its slot's link.
  - `mitten_armory` with stations and loose weapons.
  - `mitten_rocket_supply` (leg rockets) from one cabinet.
  - `interceptor_path_finding`: one PathGraph on the roof plane, used for
    plan, nearest and retreat.
  - Patrol corners.
  - All of interceptor's pistols are local to each peer, and none of its
    weapons are synced when an NPC holds them.
- **Sakura**
  - A single `mitten_npc` with its own pistol, no armory, no paths and
    `world_damage = false`.
  - `npc_target_switch` aims at the nearer living player (local or peer).
  - The six pistols and two launchers are networked through
    `shared_grabbable`, with restock.
  - The truck fleet uses shared mounts for its bed.
- **target_practice.mms** already supports:
  - a vehicle (seated NPC, `mitten_driver` turning toward the player, eject
    and re-board), as in `examples/truck-bed-demo.mms`;
  - cover, rearm, chase-the-player and resupply.
  - The priority order is hardcoded in `advance_movement`: rearm, then
    cover, then resupply, then patrol, then vehicle or wander.
- **shared_grabbable**
  - `place(id, pose)` moves an owned item onto a registered mount and
    replicates it.
  - Mounts are registered by id in `shared_mounts`.
  - An unknown mount id on the receiver drops the record after about 200 ms
    of repeats.

## Slices

Each slice is one commit and testable on its own. They are in dependency
order.

1. **Remote avatar hidden until join (Sakura).**
   - Park `remote` far below the scene (as avatar loads are staged at
     y = -10000) until the first root sample arrives, and park it again
     when the peer leaves.
   - Interim fix: the body still runs IK and skinning while parked. The full
     fix creates it on join, as interceptor does. That needs
     `shared_player_health.bind`, `arena_shields` (mount registration,
     `remote_mount`) and the target switch to accept a late remote.
2. **Squad slots in Sakura.**
   - Up to 4 slots, each with its own `shared_npc` link (unique name), spawn
     point and target switch.
   - "Add Mitten n/4" and "Remove Mitten" pedestals, as in interceptor.
   - Factor the slot, pedestal and link code that interceptor_range and
     Sakura share into one module, for example
     `characters/mitten_squad.mms`, instead of copying it.
3. **Row-1 roof paths, armory and patrol (Sakura).**
   - A PathGraph bounded to the NPC roof (row 1: three pistols, the street
     launcher and its cabinet) with the rack, stand and cabinet as
     obstacles.
   - Patrol corners and a retreat to the far corner from the player.
   - `world_damage` as in the scene.
   - NPCs stay on their roof until the invasion strategy (slice 7).
4. **Shared weapon carrying.**
   - Each slot owns a hand anchor registered as a shared mount on both
     peers. It always exists:
     - on the host it follows the real NPC's gun mount;
     - on the client it follows the puppet's, and is parked while there is
       no puppet.
     It exists from load so a late record never meets an unknown mount id.
   - `mitten_weapon_slot` places a networked weapon's grip on the anchor
     instead of reparenting the assembly. Taking a weapon claims it
     (`shared_grabbable` gains a claim-then-place that refuses held items).
   - A remote grab, drop or restock of that item disarms the NPC (a new
     `shared_grabbable` callback for changes this peer didn't make).
   - Fire gate: a scripted (NPC) shot skips the player's `can_fire` gate.
     Today `combat_health.can_fire` would stop the host's NPCs firing shared
     pistols while the host player is dead.
   - The scene's pistol `on_hit` must ignore NPC rays (`source_user` null).
     Otherwise a beam that hits the peer's hitbox counts twice: once there
     and once through `shot_lands`.
   - The puppet hides its own pistol while the NPC holds a shared weapon.
     `holding` becomes 0 none, 1 own pistol, 2 shared. There's no script
     visibility toggle, so the hidden pistol is parked.
   - On the host, NPC shots from a shared weapon aren't also sent as `SHOT`
     actions: the weapon's own replication already shows them.
   - Fix for interceptor as well: mark weapons an NPC holds so another NPC's
     armory search skips them. Today NPC B can walk to a gun in NPC A's
     hand and take it.
5. **Launchers as NPC weapons.**
   - `shared_sta_launcher` gains the weapon-slot API: `rounds`,
     `player_holds`, `set_scripted_fire`, `fire_start`/`fire_end`,
     `muzzle_pose`, `reset_grip`, a no-op `set_mode`, and a scripted load
     that syncs the shared ammo.
   - A launch reports a "rocket" shot. `shot_lands` doesn't apply:
     explosions damage players through `on_explosion` on each peer, which
     already happens.
   - The armory prefers loaded pistols, then loaded launchers, then empty
     launchers when a cabinet has rounds.
   - An empty launcher means a reload trip to the nearest cabinet, then back
     to combat. If a loaded pistol has turned up, the NPC drops the launcher
     and takes the pistol.
6. **Strategy hooks.**
   - Replace the hardcoded order in `advance_movement` with a priority list
     the scene can extend: `{ name, priority, wants(npc), begin, advance(dt)
     -> done }`. The built-ins (rearm, cover, resupply, patrol, vehicle)
     become entries, so the default order and timing stay the same.
   - Per-NPC counters the strategies read: magazines emptied, reloads, time
     in the current strategy.
   - Events at which a strategy is reconsidered: a reload completes, a
     respawn, a coordinator request.
7. **Invade the building across (Sakura).**
   - A route from the NPC roof to the target building: down the stairwell
     (`pool_building_with_stairs` and `full_stairwell` flights), or jump off
     the roof edge if that's shorter.
   - Starts after 1–2 reloads.
   - Inside, NPCs patrol and engage there.
8. **Group coordinator (Sakura).**
   - One controller over the squad. It sees each NPC's counters and wishes
     and assigns roles: roof defender, invader, driver, bed gunner.
   - Rules from the request:
     - driver when there are at least 2 Mittens, or 1 that has emptied 2
       magazines and wants to change;
     - bed gunner when there are 3 Mittens, one already drives and another
       wants to change.
   - Host only: the client sees the results through replication.
9. **Truck driver (Sakura).**
   - Walk to wherever the truck is (it moves and can be respawned, which
     replaces the chassis).
   - Board the driver's seat, using `set_vehicle_chassis` and the existing
     seated pose, eject and board code.
   - Drive a loop around the players' base and shoot at it. `mitten_driver`
     only turns toward the player today; it needs a circling mode.
10. **Truck bed gunner (Sakura).**
    - Climb into the bed: a shared mount, since the bed is already a
      registered mount for cargo.
    - Ride and shoot. Eject and recover when the truck is replaced or the
      gunner goes down.

## Complications

- **No script visibility toggle.** Hiding a subtree means parking it far
  away or removing it. Parking leaves its CPU cost.
- **Ownership.** `shared_grabbable` is a two-peer, latest-transition-wins
  prototype. The host's NPC claiming an item and a client grab at the same
  time favors the client (rank 2). The NPC then has to notice it lost the
  item and rearm.
- **Restock pulls a weapon home.** It returns an empty weapon to its rack
  60 s after its last round unless a player holds it. An NPC carrying an
  empty launcher to a cabinet for longer than that loses it, so this has to
  disarm cleanly.
- **Cabinet rounds are local to each peer.** A round an NPC takes on the
  host still shows on the client's shelf, as in interceptor's leg rockets.
  Syncing them would need networked cabinets.
- **NPC movement.** Non-physics NPCs move their root along route points and
  don't fall. Jumping off a roof needs a scripted fall (or physics for the
  jump), and stairs need route points with height. Open question: can
  PathGraph search across levels, or does it need one graph per level with
  links between them?
- **The truck is networked** (`pickup_replication`). An NPC driving it on
  the host must own the drive, and its motion must reach the client as a
  player's driving does. Respawning the truck replaces the chassis under a
  seated NPC.
- **Routes off the NPC roof.** Routes to loose weapons
  off the NPC roof fail while the graph is bounded to the roof. That's
  intended until slice 7.
- **Avatar cost.** Four NPCs on the host, or four puppets on the client, at
  current avatar cost (see compact-transform-tree.md). Each spawn is a full
  avatar load.
- **target_practice.mms is 1056 lines** (AGENTS.md split rule). Proposed
  split by responsibility:
  - `practice_health` and the shield rules;
  - NPC movement (routes, patrol, cover, rearm, chase);
  - NPC rockets (legs, flight);
  - vehicle riding;
  - the strategy runner (slice 6).
  Each keeps the single activity `FrameTick` with `bypass`, so there are no
  per-frame callbacks per module. Do the split as part of slice 6 if
  approved, or separately.

## Questions

- Which building is "across from the NPC's spawn"? NPCs spawn on row 1
  (x = -10, the second pistol rack). Across the road is the main building
  (the players' base, x = -18, z = 0, with stairs). The invasion and the
  truck assault might then target the same base.
- Should the invasion target the players' base, or the nearest building with
  a player in it?
- Truck loop: a fixed circuit around the main building, or a circle around
  wherever the players are?
- When human players are co-op against the squad: should the coordinator
  scale strategies with the number of players, or only count Mittens?

## Answers so far

- **Does dying copy the avatar?** No. `lie_down` poses the same body in
  place, and `player_death` only adds explosion effects. A player or NPC
  holds a second body only while switching avatars: the new one loads at
  y = -10000 until it's ready, then the old one is removed.
- **What is loaded besides NPC bodies?** In Sakura the remote player is
  built at load even with no peer: a second full avatar (slice 1). On the
  client, each NPC is a puppet avatar, and the host has none.

## Progress

- 2026-11-29: tracker written, from reading the code. No changes yet.

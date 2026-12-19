# Subway Station: NPC Mitten raiders

Date: 2026-12-02

Status: started 2026-12-02. Done (unbuilt): the security room's paw-print
spawner (Add, Remove, the count; host-decided in subway_control_state) and
`subway_mitten_raiders.mms`. Since 2026-12-03 raiders start on the train
(attached to its cars, two to a car), fight through the windows, and step
off onto the platform when it stops at the central station (the train's
`cars()` and `on_stop(where)`); one that goes down after getting off is
replaced by a fresh one aboard or attempts the east-tunnel pickup approach.
Raiders march from the lower platform to the security room. Showing raiders
to the other player remains planned. Part of [the Subway Station map](subway-station-map.md)
and [the control room](subway-control-room.md).

## Outcome

A computer in the security room adds or removes NPC Mittens, up to 4. Each
spawns at the far east end of the line, by the pool buildings, with leg
rockets, a plasma rifle and a shield. From there it makes its way to the
control room: driving a pickup or riding the train into the station, then
finding its way up through the stations to the security room.

## What exists to build on

- `sakura_mitten_squad.mms`: up to 4 NPC slots with Add/Remove, host-run,
  replicated to the peer (`shared_npc`), alternating pistol and plasma rifle.
- `practice_target` (target_practice.mms): walking, aiming and firing
  (`mitten_antagonist`), armory and ammo pickup, cover, leg-rocket flight,
  and vehicle seats: walk to a door, board, claim a truck's script driver.
- `friendly_driver.mms`: an NPC drives a pickup round a loop of points
  (`truck_loop_driver`).
- `mitten_leg_rockets.mms`, `plasma_rifle` (`npc = true` assembly), NPC
  shields (the squad's plasma shield values).
- `PathGraph` (MMS component): routes on one walking plane with
  rectangular obstacles (`sakura_rooftop_paths`, `interceptor_paths`).
- The surveillance turrets take a `targets()` list (NPCs join it here).

## What's missing

1. **Combat on this map.** No player health, damage or shields here yet
   (Minimal Town's arena has them: `combat_health`). NPCs need something
   to fight and turrets something to hurt.
2. **NPCs on the train.** The train is placed by script; an NPC rides it the
   way it rides a truck seat (its frame on the car), boarding when the train
   stands at a stop with a doorway beside it and getting off at the station.
   The train needs to say where it's stopped (`stopped_at()`: "east end",
   "station", "west end" or null) and where its doorways are.
3. **Somewhere to board at the ends.** The line's ends have no platforms;
   add a short one at each end (for players too).
4. **Paths through the stations.** PathGraph is one walking plane; the way
   up is several levels (platform, stairwell flights and landing, upper
   platform, corridor, security stairs, hallway). Plan: one PathGraph per
   level for open areas, joined by an authored chain of portal points
   (stair feet and tops, doorways), and the route is a list of those.
5. **Train sync.** The train runs separately on each peer today; NPCs riding
   it need the host's train (as `train_station.mms` does for the rooftop).
6. **A spawner computer.** A keyboard and screen in the security room: Add,
   Remove, and the count (N/4), host-run like the squad's pedestals.

## Behaviour (proposed)

A mission state per NPC:

1. **Spawn** (and respawn) at one of the towns at the line's ends.
2. **Get to the train.** If a pickup is free and the train isn't at the
   east end, drive it to the east end stop and get out; otherwise walk
   there. Wait on the end platform.
3. **Ride** when the train stands at the east end; get off at the station.
4. **Go up** platform -> stairwell -> upper platform -> corridor -> security
   stairs -> hallway -> security room door.
5. **In the control room**: fight whoever is there (see questions).

Throughout: fight players in sight (existing combat), fetch ammo, use leg
rockets where the existing flight logic does. Turrets shoot NPCs in sight.

## Slices

### Respawn, targeting and pickup approach

The Mittens have a truck of their own: a pickup with a plasma cannon on the
back of its bed (as in Minimal Town), parked on the main road's north
shoulder at x = 150, facing the crossing. It's the fleet's third slot. Its
cannon takes the players' weapon input, so a player can man it, and its hits
count against raiders. Raiders don't fire it yet.

Respawning raiders come back by that truck, wherever it has got to, so each
run moves their base forward. When no trip is under way and no one else is
driving it, the respawned raider becomes its driver and takes it on from the
route point nearest it. A truck left part-way, by a dead driver or a stall,
is picked up there by the next respawn. The driver also recruits the nearest
living Mitten within 100 m as passenger, and a raider that respawns while
the trip is still boarding takes the empty passenger seat. The driver
follows the road crossing and the east tunnel to the lower platform. The
raiders jump across to the platform and resume the stairwell patrol. Once
the truck is parked there, respawns appear on the platform beside it. While
it's on its way, wrecked or being replaced, respawns ride the train. A train
hitting the truck wrecks it and it respawns at its parking spot (the scene's
pickup wreck handling), which sends the next run back to the start. A lost
truck, blocked route or boarding timeout releases the pickup and
passengers.

Two-player run (2026-12-06): raiders exist only on the host, so the joining
player can't see them, they can't hurt the joining player (their hits count
only against the host's own player), and a raider could drive the Mittens'
truck off with the joining player in it, unseen. On the host that player's
avatar isn't attached to the truck, so the transport now also treats their
head over the truck as aboard (`remote_head`).

Raider replication, first cut (2026-12-06, unbuilt): the host owns the
raiders and sends them; each actor reports its own hits (server-side hit
detection later). Each raider slot is a `shared_npc` link
(`subway.raider.<i>`), on the scene's peer connect:
- Host to client: pose at 20 Hz while out, and spawn, shot, down and new
  life events. Getting off the train and a respawn are a new life on the
  same puppet, not a remove and spawn; the count still comes from the
  control state.
- The host's raiders aim at either player; a landing shot on the other
  player goes through `shared_player_health.remote_hit`.
- The client's pistol and plasma hits on a puppet go back as cumulative
  damage. Rocket splash replays on both sides and the host applies it.
- The client draws each puppet only where `visible_at` says.

Plasma shots replay as plasma bolts that only show (`shared_npc`'s
`shot_effect`), with their splash, while the puppet is drawn. The puppet
still holds the machine pistol model. Still to do: a raider riding the train or a truck is sent in world space,
so it lags its car on the client (send it relative to the car, with the
riding players); turrets aim only at the host's raiders, so a client
turret's stray hit on a puppet would count.

Keep route following and pickup ownership in a Subway transport module.
The scene supplies the fleet, and the generic practice NPC supplies
vehicle boarding and life state. For a future split, move practice NPC
health, vehicle handoff and patrol into cohesive modules, and separate
Subway scene combat wiring from room content and turret scheduling.
Preserve batched rail geometry, cached target positions and existing
vehicle replication. Check target eligibility on the cached turret target
before firing, without rebuilding the target list every frame.

Validate a 30-second NPC respawn at the truck, a dead target becoming
ineligible while cached, boarding with and without a nearby passenger, a
trip resumed from mid-route, respawns on the platform once the truck is
parked there, the train wrecking the truck in the tunnel, lost vehicle
ownership, and platform handoff. Verify the pickup route with the live
train and collision geometry.

1. Combat basics on this map: player health and shield, NPC damage, turret
   hits count (reuse the arena's `combat_health`).
2. Spawner computer + squad slots at the east end (no mission yet: they
   fight where they spawn).
3. End platforms; train `stopped_at()` and doorway points; NPCs board,
   ride and get off.
4. Station routes (per-level PathGraphs + portal chain); walk to the
   security room.
5. Pickup approach through the east rail tunnel after a respawn.
6. Train and NPC sync for the peer.

## Launchers and leg rockets (2026-12-03)

The station has an STA launcher on each floor (the lower platform's east
end; the upper hall's north wall, with a rocket cabinet) besides the spawn
armory's cabinets. Raiders should take them:

- **Leg rockets:** `mitten_rocket_supply` already sends an NPC to the
  nearest cabinet to fill both thighs (faster running, flight when
  attacked), but only for NPCs that walk (`physics = true` with a path
  planner and a route), as the interceptor range's do. Comes with the walk
  from the platform (slice 4): give raiders the station's cabinets as a
  rocket supply.
- **Launchers:** NPCs fire pistols and plasma rifles only. A launcher is a
  new NPC weapon kind (`weapon = "launcher"`: aim, fire a round, reload from
  a round carried or a cabinet), and `mitten_armory` stations for the two
  launchers so raiders go and take them.

## Questions

- What should they do in the control room: attack whoever is there, take
  over the turrets, or something else?
- Should the pickups take them anywhere else (they can't fit the tunnels)?
- Player health: Minimal Town's (health bar, damage, respawn on the spawn
  spot), or something simpler here?

## Drawing by room (2026-12-04)

Raiders are drawn only in your room or one room away (the room graph's
loaded rooms; `visible_at` in `subway_mitten_raiders`, checked with
retargeting four times a second, `raiders.visibility`), and outside any
room (tunnels, the train, outside) within 30 m. Undrawn raiders still move
and fight. When raiders get vehicles (trucks), give those the same test,
including any that drive into the mountain.

### Practice target module boundary

Extract leg equipment and evasive flight from `target_practice.mms` into a
controller that the existing NPC activity tick advances. Keep loadout and
damage hooks explicit, and avoid per-frame equipment scans when grounded.
Validate cabinet resupply, starter loadouts, airborne firing, and seat
transitions. Compare the NPC tick profile with four active raiders.

### Three-raider deployment

The third slot stages beside the squad pickup for the east-tunnel trip.
The first two keep their existing spawn route. The staged driver waits if a
player has the truck, and the host reuses the existing driver claim, route and
platform exit. A truck already parked at the station needs no new trip.

When splitting `subway_mitten_raiders.mms`, keep slot spawning, routing and
deployment together and move route authoring and replication setup out.
Keep occupancy retries on the existing slow tick and vehicle controls on
the current frame tick. Validate one driver assignment on the transition
from two to three, waiting for an occupied truck, and brake and release at
the platform. Compare the raider tick with the same number of active NPCs.
## Follow-up organization

Extract map-specific spawn positions and on-foot route authoring from
`subway_mitten_raiders.mms` when approved. Keep replication, four-per-second
retargeting, transport callbacks and per-slot state together. Validate the paw
controls, respawns, and the third raider mounting the truck on both maps.

## Separate station objectives from raider lifecycle

Keep door attacks and console operation in the mitten behavior modules. Move
station navigation out of subway_mitten_raiders.mms separately from spawning,
transport and networking. Keep the staggered decision loop and shared network
beat. Verify train disembarkation, door breaches, desk order and frame costs
with four raiders in both station layouts.

# Subway Station: attack drones (small trucks) run from the security room

Date: 2026-12-03

Status: proposed, sliced; not started.

## Outcome

Small armed trucks ("attack drones", about 1 m wide) that defend the
station against the Mitten raiders. The security room controls them: each
monitor's keyboard gets four more keys for drones in its camera's area:
Patrol (on/off), Arm (on/off), Spawn and Despawn. A player can have up to
four drones out at once across all areas (another player could have their
own four later). Drones are NPCs: they drive themselves, and shoot raiders
and never players.

## Reused pieces

- **Body:** the pickup (`pickup_truck.mms`, or the lighter prototype)
  scaled to about 1 m wide. Check its colliders, suspension and wheels scale
  with it (a `small_truck(options)` prefab owns the scale and any
  adjustments).
- **Gun mount:** the surveillance camera's pan/tilt head with its machine
  pistol at 0.085 scale (`surveillance_camera.mms`), which already holds a
  weapon that's large next to its body. Fixed in burst mode. It brings arm,
  scan, sight checks, tracking and firing; a `targets()` function decides
  what it may shoot.
- **Driving:** the pickup's `set_control_input({ throttle steering brake })`;
  `vehicle_patrol.mms` drives a vehicle with no occupant through it.
- **Targets:** `raiders.positions()` (the room map's tracker) as the drones'
  `targets()`.
- **Keys:** `computer_keyboard.mms` and the control room's per-monitor
  key handling (Capture, Camera, Arm, Scan today), through the shared
  control state so both players' rooms agree.

## Factions

For now the scene's `targets()` per drone is the faction rule: raiders'
points, not players'. When there are more kinds of NPC, tag roots
(`root.faction = "raider" / "security"`) and have a shared
`hostiles_of(faction)` that both raiders and drones use; raiders would then
shoot drones too.

## Slices

1. **`small_truck(options)` prefab:** the scaled pickup with the camera
   turret head and pistol on its bed (burst), `set_armed`, `set_scanning`,
   `targets()`. Parked, armed, it shoots raiders in sight.
2. **Control script:** patrol a route (a loop of points per area, from the
   room graph's rooms and their door waypoints, or authored per camera area)
   with `set_control_input`; stop and turn to fire when a target is in sight.
3. **Keys:** four more per monitor keyboard (Patrol, Arm, Spawn, Despawn)
   for that monitor's area; the control state keeps each area's drones and
   the player's count (at most 4); host-decided like the doors and the
   Mitten count.
4. **Raiders fight back:** raiders' targets include drones; drones take
   damage (the pickup's damage cells, scaled) and respawn from the security
   room's spawn points.
5. **Sync:** drones' poses and shots to the peer (the turrets' existing
   shot replay; the pickup's network pose).

## Questions

- Where are each area's spawn points and patrol loops (one per camera)?
- Does Despawn remove the nearest drone in that area, or the newest?

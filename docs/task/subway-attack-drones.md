# Subway Station: attack drones (small trucks) run from the security room

The scaled pickup prototype has been removed. This plan is kept for a future purpose-built model.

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

6. **Remote control from the security room.** Done as an in-game VR
   headset (2026-12-03, unbuilt; `control_room/remote_headset.mms`, which
   replaces the viewing scope): put it on your head slot to be in the unit
   picked on its stand (cameras, and drones added with `add_unit`), take
   it off or press B to come back, A to go back in while worn. Right stick
   aims, left stick drives a drone, triggers fire (logged), controllers
   show in the view at your hands' pose relative to your head. The Subway
   Station parks one armed drone on the lower platform (slice 1:
   `vehicles/small_truck.mms`). Original plan: A Drive key on a monitor
   (or the drone's card on the room map) takes over one drone: the headset
   view moves to a camera on the drone (a `CXR` on its gun mount, made
   active like the scope's), the player's own avatar stays seated in the
   room, and the controllers (not hands: there's no avatar at the drone)
   show as controller models (`xr_controller_model`) in front of the view.
   Left stick drives (the drone's `set_control_input`), right stick or head
   aims the gun, trigger fires; a Return button on a small panel by the
   controllers (and the B button) hands the view back, as the scope's leave
   does. While driven, the drone's own patrol and targeting pause
   (`set_manual`). Taking damage or the drone being destroyed returns the
   view. The peer sees the drone move and fire as usual (its pose and shots
   are already synced).

## Turret area awareness (2026-12-03, unbuilt)

The station's turrets now guard their cameras' rooms (`CAMERA_ROOMS`, by the
room graph's `locate`): anyone in a turret's room draws its aim whether it
sees them or not, and it fires once they're in sight. Shots that land on the
local player cost `TURRET_SHOT` (0.4 of 10) health every 0.35 s; the local
player has no hit zone, so the turret decides its landed shots itself
(`on_shot`), as the raiders do. Drones will be a separate target kind the
turrets leave out.

Every camera now watches whether armed or not (only armed ones track and
fire): with someone in sight it captures to the monitors at once and every
2 s while they stay in sight, but only while the security room is drawn,
holding the camera's station drawn for the capture. Station cameras are
drawn with their station's view, so the room graph hides them with it.
Raiders march at 1.2 m/s (target_practice's travel_speed; it was 1.94).

## Questions

- Where are each area's spawn points and patrol loops (one per camera)?
- Does Despawn remove the nearest drone in that area, or the newest?

# HandPoseDriverSimulationSystem: simulated hand drivers for pointing, reaching and holding

Date: 2026-12-03

Status: slices 0 to 2 landed 2026-12-03, unbuilt and untested:
`AVC.left_hand_target` / `right_hand_target` with `HandProxy.left/right(source)`
(pass-through while tracked); `HandPoseDriverSimulationSystem` (untracked
hands reach for what `.pointer(ref)` holds or points at among grabbable
things; tracked hands report `HandProxySeparated:` / `HandProxyJoined:`);
the rooftop player binds both arms through proxies, gives the desktop right
hand the mouse pointer and shows ghost controllers (xr_controller_model) in
XR third person while a hand is separated. Next: 3 (reach-to-grip and
to_hand for desktop grabs), 4 (aiming held props), 5, 6.

## Why

Without tracked hands (desktop players, NPCs, and XR players seen in third
person reaching past their own arms) the avatar's arms hang at rest while
pointers aim, grab and hold: props float in front of the camera, nothing
points, and in third person the avatar doesn't seem to do what the player
does. A simulated hand driver gives an arm a target the way a tracked hand
does, from the pointer's aim, the object being reached for, or a held prop's
grip, and the existing two-bone arm IK does the rest.

Builds on [untracked pointer holding](untracked-pointer-holding-pose-driver.md)
(the holding design and its ownership rules), [arm IK requires a hand pose
driver](avc-arm-ik-requires-hand-pose-driver.md) (why AVC must not invent
targets), and [Grabbable.to_hand](grabbable-to-hand.md) (the solved-hand
grip frame).

## Where it plugs in

AVC creates an arm's TwoBoneIK chain only when the arm has an enabled
`ControllerXR` hand driver with a raw target Transform under it
(`arm_ik.rs`, `classify_arm_ik_eligibility`). A simulated driver is a
second kind of hand driver: a component AVC accepts in the same place,
whose raw target Transform a native system writes each frame instead of
OpenXR. Everything after the target (bend planes, limits, grip attachment,
debug draw) is shared.

A tracked hand stays authoritative. The simulated driver owns an arm only
when no valid tracked hand does, and hands ownership back by blending, never
by snapping.

## Slices

0. **Controller proxies in XR third person, only where the hand isn't.** While the avatar's
   hand is at the controller, the hand is the proxy and nothing else
   shows. When they part (the controller past the arm's reach, an arm with
   no IK, a hand busy holding something while the controller moves on),
   a faint ghost controller appears at the tracked grip pose with its ray,
   fading in with the gap (from about 5 cm) and out as the hand catches
   up. Mostly MMS: the solved hand's grip (`Grabbable.to_hand`'s frame)
   and the controller pose are both readable; comparing them at a low
   rate is enough. XR in third person only: in first person your real
   hands are where you see them, and desktop has no controllers.

1. **The driver and its rest pose.** `HandPoseSim` (left/right) as a hand
   driver AVC accepts; the native `HandPoseDriverSimulationSystem` writes
   its target. With nothing to do the target is the arm's rest hand pose,
   so the IK changes nothing (guarding against the old reach-to-origin bug).
   Retained bindings per arm; no per-frame queries, no MMS FrameTick.
   Validate: desktop avatars look exactly as before at rest.

2. **Point.** While a pointer is aimed (hovering something interactive, or
   a button held), the arm on its side points along the ray: the hand on
   the shoulder-to-hit line at most about 85% of the arm's reach, index
   aimed along the ray, eased in and out. Desktop mouse pointers first;
   XR pointers in third person when the hand isn't tracked.

3. **Reach and grab.** On GrabStart within reach (from the shoulder), the
   hand goes to the object's grip, then `Grabbable.to_hand` attaches it to
   the solved hand. Out of reach: point, and the object comes to the hand
   as it levitates now. Release blends the arm back to rest.

4. **Hold and use.** Held props sit at their authored grip; the holding
   arm aims the prop along the pointer (a pistol at what you point at, a
   gohei held upright). Frame order: target from aim (not from the prop),
   solve, attach, then muzzle poses for firing. The untracked holding
   ticket's acceptance list applies: pistol pick up and fire with keyboard
   and mouse, gohei, regrab, left/right choice, missing-bone fallback.

5. **Ownership and tracking.** Tracked-hand takeover and tracking loss
   (a policy, not a flip per missing sample); two avatars independently;
   the driver off for a hand that's tracked.

6. **Scripts and NPCs.** MMS access: `sim.point_at(point)`,
   `sim.reach(target)`, `sim.hold(prop)`, `sim.release()`, so NPCs (the
   Mitten raiders' rifles) and scripted scenes use the same arms.
   Remote desktop players: their simulated targets travel as hand poses
   on the existing channels, so peers see them point and hold.
   Landed 2026-12-30, unbuilt: `HandProxy.simulated_pose()` gives the
   target as a tracked hand's pose, `rooftop_player`'s `hand_pose(side)`
   picks it or the tracked one, and `peer_players` sends it on the tracked
   hands' channels as valid (nothing but the invalid flag at rest). The
   peer's proxies have `ease_tracking`. Still to do: a held item's pose
   travels separately from the hand; mount it on the peer's hand grip
   instead, as worn equipment is.

## Desktop hands with keyboard and mouse (2026-12-06, user plan)

Goal: a desktop client can hold and fire weapons, so two players can be
tested on one machine. Reported now: in XR third person the avatar's
arms don't point where the controllers point (the ghost controllers show
where they are, but pointing at the ground or an object doesn't move the
avatar's hand there); the desktop arms don't hold what's grabbed.

- **Pointer lock first (landed 2026-12-06, unbuilt):** a `PointerLock`
  component (`PointerLockSystem`), honoured only by the winit window
  (desktop, Camera3D; never Android). Locked, mouse motion is mouse look
  with no button held and the pointer aims from the window's centre.
  Escape frees it (Escape quits only when not locked), a left click takes
  it again, losing focus frees it. MMS: `PointerLock.new()`,
  `.enabled(bool)`, `set_enabled(bool)`, `locked()`.
- **Hold any grabbed object:** a desktop grab puts the object in the hand
  (slices 3 and 4), any grabbable, not just weapons.
- **Hand distance on the wheel (experiment, not final UX):** the scroll
  wheel moves the hand proxy nearer or further from the chest, smoothed
  (wheels step coarsely; a Transition may do); the existing arm IK bends
  the elbow.
- **One hand with the mouse:** holding a modifier makes mouse look move one
  hand instead of the view and body: left Ctrl the right hand, right Ctrl
  the left hand. Input settings get a keyboard and mouse section choosing
  the modifier (Ctrl, Alt, or Cmd / Option on a Mac).
- **XR third person pointing:** an untracked-looking hand (the controller
  away from the avatar's hand) points along the controller's ray (slice 2
  for XR pointers).

### What's in place and what's missing (code reading, 2026-12-06)

In place:
- `Grabbable.to_hand(true).hand_offset(...)` on the machine pistol and
  plasma rifle grips; `grabbable_system::start` attaches a to_hand item to
  the pointer's `avatar_grab_attachment` (a grip frame under the solved
  hand bone) and eases it to the hand offset.
- The rooftop player's desktop right hand has
  `HandProxy.right(...).pointer("local_desktop_pointer")`; the simulation
  moves it toward what the pointer holds or points at, at up to 85% of the
  arm's reach, eased.
- `PointerLock` and `InputState::mouse_look_delta` (locked: raw motion is
  look, the right button is free).

Missing:
1. **The desktop pointer has no avatar grip.** AVC
   (`avatar_control_system/hands.rs`, `ensure_hand_grab_attachment`) gives
   the grip frame only to pointers under the XR controller, so a desktop
   grab falls back to levitating the item at the grab distance along the
   ray, and the simulated hand chases the levitating item. Fix: also give
   it to the pointer a simulated HandProxy names for that arm.
2. **A hold pose.** While holding, the simulated hand should sit at the
   shoulder plus the aim direction (the pointer's ray) times a hold
   distance, oriented along the ray so a gun points where you look; not at
   the held item (which, attached to the hand, would chase itself).
3. **Buttons like XR.** Desktop: the left button both grabs (press) and
   drops (release) (`gesture_grip.rs`, `pointer_system.rs`), and weapons
   fire on Space (`ship_input_controller` forwards only Space). Wanted: the
   right button is the grip (grab and hold, as XR's grip), the left the
   trigger (fire and press UI). Map desktop right to the pointer's
   grip_pressed/down/released; stop the desktop left grab; forward the left
   button to held tools as the trigger. Unlocked, a right-button drag still
   looks around; locked, it's only the grip.
4. **Hold distance on the wheel** (smoothed toward the target, clamped to
   the arm's reach), only while holding (the wheel scrolls panels
   otherwise).
Items 1 to 4 landed 2026-12-06, unbuilt: AVC always makes the grip frame
(`ensure_hand_grab_attachment`) and the simulation lends it to the proxy's
pointer; while the pointer holds something the hand holds it along the
pointer's ray (`HOLD_FRACTION` of the arm, the wheel moving it between
`HOLD_NEAR` and `HOLD_FAR`, eased); desktop right is the pointer's grip
and left its trigger (`pointer_system.rs`, `gesture_grip.rs`), and
`ship_input_controller` forwards the left button to held tools as Space.

Item 5 landed 2026-12-06 too, unbuilt, with the keys fixed (left Ctrl the
right hand, right Ctrl the left; `InputState::hand_look`): while held, mouse
look leaves the view and turns the held hand off the ray about the shoulder
(up to about 80 degrees sideways, 70 up or down), cleared when the hold
ends. Still to do: the input settings choice of modifier, pivoting about the
elbow instead, and turning a hand that holds nothing.

Fixed 2026-12-06 (flat test: a mouse grab levitated the gun off to the
side, no arm near it; Ctrl did nothing): the local desktop player's XRHands
are `external(true)` (so OpenXR never drives them), and `external` marks a
hand valid. Valid, its HandProxy passed the target through to the fixed
`_left/right_target` points in front of the body and never simulated: no
grip lent to the mouse pointer (the grab levitated) and no hold pose (the
arm stayed on the fixed point). `rooftop_player` now sets both desktop hands
invalid after building them; its peers get the same flag and rest the arms.
Also: the hand key is a setting (`InputSettings.keyboard.hand_modifier()`,
`set_hand_modifier("ctrl" | "alt")`, saved in input-settings.json, in the
input settings panel's "Keyboard and mouse" row); physical keys, so an
OS-level Ctrl/Alt swap doesn't follow. `MITTENS_HAND_TARGETS=1` draws a
marker on each hand target (cyan left, magenta right; the long side points
along the hand's -Z, the white nub is +Y). Still: the hand key takes mouse
look even while that hand holds nothing.

5. **Ctrl moves a hand.** While the modifier is held, mouse look stops
   turning the view and body and yaws and pitches the hand's hold
   direction about the elbow or shoulder (left Ctrl the right hand, right
   Ctrl the left); input settings choose the modifier.

## Order

0 first: it's small and mostly MMS, and shows where your hands really are
whenever the avatar's can't follow, which is much of what feels wrong in
third person. Then 1 and 2 together (the driver and pointing), so there is
something to see; then 3 and 4; 5 and 6 as needed.

## Constraints

Native per-frame work only for arms the driver owns, and only vector math
on retained bindings. No synthetic XR input, no selector discovery per
frame. AVC's existing arm IK and grip paths stay the single solver.

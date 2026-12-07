# Security room: the covered attack switch

Date: 2026-12-06

Status: landed (unbuilt, untested).

Related: [subway-security-split.md](./subway-security-split.md),
[security-room-wired-headset.md](./security-room-wired-headset.md).

## What it is

Beside each of the security room's three keyboards, on the desk to its
right, a small grey box carries one square red button, raised a little,
under a mostly clear hinged cover (`control_room/attack_switch.mms`). There
is no label. The button reads OFF or ON on its top (through the cover) and
glows red (an emissive shell and a gaussian halo) only while on.

- Click the cover (XR trigger or the mouse's left button) to swing it open
  about its back edge; click it again to shut it.
- With the cover open, click the button to flip it.

On, armed turrets shoot players as well as raiders. Off (the default),
armed turrets shoot only raiders. They still watch players, report
sightings and take captures, and the monitor lights still show who they
notice.

A cable runs from each switch's back, behind the monitor's foot, to that
desk's mini PC. Another runs from each keyboard's back to the PC.

## How it works

- **State and sync:** in `subway_control_state` (the room's shared state),
  `covers[m].open` per desk and `attack_players`. The presses are
  `toggle_cover(m)` (kind 8) and `toggle_attack(m)` (kind 9). The host
  applies kind 9 only while desk m's cover is open, so a press that arrives
  after the other player shut it does nothing. Both travel the existing
  path: the host decides; the other player sends presses until they're
  acknowledged and follows the host's snapshot. The snapshot gained the
  `covers` (bit mask) and `attack` fields, so both players need this build.
  Listeners hear `"cover"` (by desk) and `"attack"`. The hinge's open or
  shut state is what's synced; each machine swings the cover itself
  (0.35 s).
- **Room:** `control_room` builds the switches only with a control state.
  Every desk's switch shows the one shared `attack_players`, and each has
  its own cover.
- **Turrets:** a `surveillance_camera` target entry may carry
  `hostile = false`. An armed turret passes it over (its nearest hostile
  target instead) and drops it if it was already tracking it. Unarmed, it
  still notices the entry and reports it. `subway_loop_security` gives the
  local player's entry `hostile = control.state.attack_players`, refreshed
  every 0.2 s. Each machine's turrets shoot only its own player, so the
  shared switch covers both players.
- **Cables:** `desk_hardware` takes `keyboard_z` and `peripheral_x`. Both
  cables lie on the desk and enter the PC's right side, in the same
  combined cable mesh as the rest. The keyboard's runs left of the monitor's
  foot and the switch's runs behind it.

## Behaviour change

Before this, an armed turret shot the local player whenever it had them.
Now that needs the switch on. Raiders are targeted as before.

## Validation

1. Subway Station, flat: in the security room, each keyboard has a grey box
   to its right with a red button under a clear cover, reading OFF and
   dark. Cables run from the box and from the keyboard to the mini PC
   under the monitor's left side. They don't pass through the monitor's
   foot or the other cables.
2. Click the button with the cover shut: nothing changes (the cover takes
   the click and opens). Click the cover: it swings up and back. Click the
   button: ON, a red glow, and every desk's button shows ON. Click it
   again: OFF.
3. Arm a turret with the switch off and stand in its view: it watches (its
   light goes yellow or red) but doesn't fire at you. Switch on: it turns
   and fires. Raiders get shot either way.
4. Two players: one opens a cover and switches on; the other sees that
   cover open and every button ON, and their own turrets now fire at them.
   The non-host presses too (sent to the host and acknowledged).
5. XR: the same with the controller's trigger.

## Uncertain

- `Opacity.opacity(0.22)` on the cover's plain cube (subway_car's glass
  pairs it with a glass material) is assumed to draw see-through.
- The cover is click-to-toggle, not grab-to-swing, so it works with the
  mouse. A grabbable hinge (as stall_door) could come later if wanted.

# Picking up: hold or toggle, for tools and other objects

Date: 2026-12-06

Status: landed (unbuilt).

## Preference

Two input settings, saved in the user's input-settings.json
(`tool_grab_mode`, `object_grab_mode`), each `hold` (default: the grab
lasts while the grip is held) or `toggle` (a press picks up, letting the
grip up keeps holding, the next press lets go):

- **Tools**: grabbables marked `Grabbable.tool(true)`: the machine pistol,
  plasma rifle, STA launcher and the gohei.
- **Objects**: every other grabbable (later: things to pick up and throw;
  throwing isn't supported yet, and the release path stays the same so it
  can be added on the let-go).

They apply to XR grips and the desktop right button alike, and only to
picking things up: climbing always holds; mounting, dragging and UI presses
aren't grabs.

MMS: `InputSettings.grab.mode("tools" | "objects")`,
`InputSettings.grab.set_mode(kind, "hold" | "toggle")`; the input settings
panel's "Picking up" rows.

## Where

`gesture_grip.rs`: `GrabToggle` (set each frame from the settings in
`system_world_update.rs`) and `GripGestureState.tool`, read from the owner's
Grabbable at grab start. A press on a pointer already holding a toggled
grab ends it; a release of a toggled grab is ignored.

`gesture_system.rs` is 1859 lines; this added one field there. Proposed
split (not done): move the drag gesture state machine (press, drag start,
drag update policies) into `gesture_drag.rs` beside `gesture_grip.rs`, so
`gesture_system.rs` keeps the struct, handlers and the tick that calls both.
No hot-path change: both are per-pointer per-frame loops over the same hit
snapshot.

## Validation

- Unit: `toggled_tools_stay_held_until_pressed_again_and_other_objects_still_hold`,
  the settings round trip in `input_settings_system.rs`, `tool(true)`
  round trip in `grabbable.rs`.
- Flat, Subway: set Tools to Toggle; right-click a pistol, let the button
  up: still held; left click fires; right-click again: let go. A non-tool
  grabbable still drops when the button comes up.
- XR: the same with the grip; climbing still needs the grip held.

# Subway Station control room

Date: 2026-12-02

Status: proposed. Part of [the Subway Station map](subway-station-map.md).

## Outcome

A security control room off the upper station where whoever is in it can see
other parts of the station: three LCD monitors on shelves, each with its own
keyboard, show snapshots from ceiling surveillance cameras, and a viewing
scope lets a player look through one camera live and steer it.

Everything is real and interactive rather than skeuomorphic: plain shapes,
working buttons.

## Reusable assets

| Asset | What |
|---|---|
| `control_room.mms` | The room: roughly a cube, a little wider than deep; shelves mostly for screens; monitors, keyboards, stool and scope placed in it. Takes the camera list as an option. |
| `lcd_computer_monitor.mms` | A thin bezel and stand round a screen that shows a camera capture texture (or "no signal"). |
| `computer_keyboard.mms` | A flat keyboard with large pressable keys. First version: two keys, **Capture** and **Camera**. |
| `rolling_stool.mms` | A stool with a backrest on a post, and short cylinder wheels on a star base. Sittable later. |
| `surveillance_camera.mms` | A ceiling-mounted camera body on a pan/tilt mount; its lens is the capture viewpoint. |
| `camera_scope.mms` | A viewer on a post with toggle and radio buttons: which camera it shows, and on/off for the third-person view. |

## Interaction

- **Capture** renders the monitor's selected camera once, into that
  monitor's screen texture: a still snapshot, not a live feed.
- **Camera** cycles the camera that monitor shows (and captures).
- **Scope:** put your head into the scope and your view becomes the scope's
  selected camera, live. Your head turns look around within limits, or the
  sticks (XR gamepad, or the in-game virtual sticks on hinges) pan and tilt
  the camera. Pulling your head back out of the scope returns your own view;
  grip also exits. Radio buttons on the scope pick the camera; a toggle turns
  the third-person view on and off.

Recommendation: start the scope with **head out of the scope zone or grip
exits**. Head exit needs no button and matches how a real scope works; grip
is the fallback when the view makes the zone hard to leave.

## Map additions

From the upper station: a hallway beside the stairwell running the opposite
way (west), to a second stairwell back down, then a hallway to the security
room. Off the first hallway, a washroom hallway and a women's washroom that
lazy-load (built the first time you come near, using the subtree rendering
switch once it exists, otherwise built on approach).

## Engine work

1. **Camera capture (render to texture, on demand).** A `CameraCapture`
   component on a transform: `capture()` renders the scene once from that
   pose into its texture (mono, low resolution such as 512 x 288), which a
   material can sample. Build it on the existing mirror capture path
   (offscreen target + `RenderView`), without the reflection: a mirror is
   already "render the scene from another camera into a texture". Cost is
   one extra scene render per press, not per frame. A live variant (every
   frame or a few times a second) is a later option for the scope.
2. **Remote view.** Switch the local `CameraXR` (and `Camera3D`) to render
   from another transform, keeping headset rotation (optionally) and eye
   separation, without moving the player. The third-person camera already
   publishes an offset view the same way; this generalises it to any pose.
   The scope uses it; exit restores the player's own view.

## Multiplayer

Captured images don't travel: each peer renders its own capture locally.
What syncs is small state: each monitor's selected camera and a capture
counter (so a press on one peer captures on both), each camera's pan/tilt
while steered, and who is using the scope.

## Slices

1. Assets (monitor, keyboard, stool, surveillance camera, shelves, room) with
   working buttons that only change labels.
2. Camera capture in the engine; Capture shows a real snapshot.
3. Map: hallways, second stairwell, security room; cameras placed round the
   stations; washroom hallway and washroom, lazy-loaded.
4. Remote view in the engine; the scope.
5. Multiplayer sync of the state above.

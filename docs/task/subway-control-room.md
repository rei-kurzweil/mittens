# Subway Station control room

Date: 2026-12-02

Status: first slice written 2026-12-02, not yet built or run. Part of [the
Subway Station map](subway-station-map.md).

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

1. **Camera capture (done, unbuilt).** A `Camera3D` with
   `capture_target(width, height)` never becomes the window camera; each
   `capture()` renders the scene once from its pose (mono) into its own
   texture and then emits `CaptureReady` on it. Surfaces sample the last
   capture with `Texture.camera(camera)` (the runtime texture
   `capture.camera.<guid>.color`).

   ```mms
   let feed = C3D.capture_target(512, 288) { fov(70.0) }
   T.position(10.0, 5.6, -36.0).rotation(-0.5, 0.8, 0.0) { feed }
   R.square() { screen_material Texture.camera(feed) }
   feed.capture()
   on(feed, "CaptureReady", fn(event) { ... })
   ```

   Path: `capture()` counts a request on the component;
   `CameraSystem::publish_camera_captures` (each frame, after mirrors) queues
   a `VisualCameraCapture` with the camera's view and projection; the
   renderer's `render_camera_captures` renders it on the mirror offscreen
   path (`RenderViewKind::Mirror` with no plane exclusion) for the window and
   XR frames, publishes the image to the runtime texture and reports it
   done; the next frame emits `CaptureReady`. Not gated by the mirror pause.
   Later: `.live(hz)`, `.exclude(subtree)`.
2. **Remote view: no engine work.** Each surveillance camera carries a
   `CameraXR`, off until used; the scope enables it and makes it the active
   headset camera (`make_active_camera()`), turns the player's walking off
   and sends the sticks to the camera's pan and tilt, then makes the
   player's `CameraXR` active again.

To check first: whether the capture comes out upside down on the monitors
(render targets and texture coordinates may disagree on V), and whether the
scope's view follows head rotation (a plain `CameraXR` under a fixed mount
may not apply headset motion; the sticks steer it either way).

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

### Turret protection and dead feeds

The plasma and pistol mounts have 60 hull health. The STA mount has 72
and reloads in 12 seconds. Each armed mount has a 50-point shield
(5 world-damage units) ahead of its hull. One third hull damage stuns it
until the repair timer completes. Full hull damage disables it permanently.
An ammo box on the opposite side of each camera has 1.5 times the mount's
hull health and detonates if destroyed. It disables the turret even when
its hull and shield are intact.

Unavailable feeds clear their old snapshot and show NO SIGNAL. Launch
with `MITTENS_CAMERA_STATIC=1` to use animated static for permanently
destroyed feeds.

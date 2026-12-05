# Task: emotes, emote panel and emote wheel

## Status

The [MMS wheel](../../assets/components/ui/emote_wheel.mms) and
[starter facial presets](../../assets/components/animations/facial_emotes.mms)
are available in the [desktop preview](../../examples/emote-wheel.mms).
The XR settings and production wheel activation are planned. The
[starter expressions proposal](../draft/starter-facial-emotes.md) records
the avatar targets and slot labels for review. Later pose
emotes depend on [transitionable avatar pose layers](avatar-pose-transition-layers.md).
Gesture mappings depend on [hand gesture recognition](hand-gesture-recognition.md).

## Outcome

Emotes are named, reusable expressions an avatar can perform: morph weights,
a pose blended into any bones, or an animation clip, alone or combined. A
quick emote wheel triggers them in VR; an emote panel in the dock browses
them and assigns them to wheel slots, buttons and hand gestures.

## Model

The emote's name is its identity, not a morph target index.

```mms
// Definition: what the emote does. Shared, browsable.
Emote {
    name
    color                   // default colour wherever the emote is shown
    ?morph                  // { "<morph label or canonical channel>": weight, ... }
    ?pose                   // a PoseCapturePose, blended in
    ?clip                   // an Animation over bones and/or morphs
    ?blend_in, ?hold, ?blend_out   // seconds; hold = null means "while held"
    ?override_tracking      // default false: tracked head/eyes/hands win
}

// Instance: how this player/avatar triggers it.
EmoteInstance {
    emote                   // reference to an Emote definition
    ?wheel_index            // 0–5, or none
    mappings                // [ button combo | hand gesture name, ... ]
}
```

- A definition can have several instances; editing it changes every place
  it appears.
- `wheel_index` is optional: an emote can be gesture-only.
- Instances are per avatar and saved with the avatar's settings (next to the
  Humanoid calibration), so avatars can map the same input differently.
- Conflicts are rejected in the panel with a clear message, never resolved
  silently: two instances on one wheel index, or a mapping that reuses a
  bound input (grip grab, left menu button home, …).

## Emote playback

- **Morphs**: the preview applies and releases a whole-face target at full
  weight. MMS can read and write by exact imported label through
  `morph_weight` and `set_morph_weight`. Add blend timing and target
  enumeration for the emote panel. Group the enumeration by label because
  one label can span multiple primitives.
  Emote weights must compose with AVC's blink and viseme drivers; define the
  order (for example: emote weight is the floor, trackers add on top, or the
  emote suppresses visemes while active).
- **Poses**: blend a `PoseCapturePose` in over `blend_in`, hold, blend out.
  This is the pose layer from the transition-layers ticket; build on it
  instead of a separate mechanism. Any bones, including tails, ears and
  props.
- **Clips**: play an `Animation` once or while held.
- **Tracking precedence**: AVC's tracked head, eyes and hands win over
  emote-driven bones unless the emote sets `override_tracking`.
- **Networking**: replicate the active emote by name and start time, not
  per-frame bone or morph values.

## Emote wheel (VR)

### XR stick settings

- Add a left-stick row to the existing Input settings panel. **Move and
  strafe** is the default and uses the current facing-relative movement.
  In **Teleport and snap turn**, up/down initiates forward/backward teleport
  and left/right snaps yaw by 30° once per deflection. Holding the stick
  sideways produces one turn. Returning to neutral rearms it.
- Add **Emote wheel** to the existing right-stick options alongside orbit,
  turn, and off. In this mode the right stick belongs to the wheel, including
  when locomotion would otherwise fall back to the right stick.
- Use the existing [input preferences](../../src/engine/ecs/system/input_settings_system.rs)
  and `InputSettingsChanged` event so both settings persist and stay in sync
  with the [MMS panel](../../assets/components/panels/input_settings_panel.mms).
  Decide how teleport selects a valid landing point and resolves diagonal
  input before implementing that mode.

### Wheel input

- Open the wheel on a right-stick deflection past a radial threshold in
  **Emote wheel** mode. Any direction can open it.
- Route the stick vector to the MMS wheel while it is open. Cancel an open
  wheel when the mode changes or the controller disappears. Raw axis events
  may stop without a final centre sample.
- Decide which gesture confirms a highlighted emote and which cancels the
  wheel. Returning to centre clears the highlight. Desktop activation and
  selection can be designed separately.

### MMS geometry and cursor

- Build an importable MMS asset with six labelled
  `Renderable.partial_annulus_2d()` segments and a
  `Renderable.circle_2d()` cursor. Use the slot count to calculate the
  segment angles so more slots can be added later.
- Move the cursor with the two-axis `XrAxisChanged` value and use its angle
  outside the deadzone to select a segment. The [XR gamepad example](../../examples/input-xr-gamepad.mms)
  already shows both stick dots following this event. Build the geometry
  once and update the cursor transform and selected segment on input.

### Analytic segment glow

- Give the selected segment an additive halo that follows the curved inner
  and outer edges and the ends of its partial annulus. Evaluate falloff
  analytically from the segment shape. Keep the halo in the existing glow
  pass and reuse its resources as selection changes.
- Use the active highlight from the [inventory grid draft](../draft/inventory-grid-mms.md)
  as the visual reference. The current [glow splat helpers](glow-splat-material-base.md)
  offer polynomial and Gaussian falloff. Add support for partial-annulus
  coverage so the halo follows the wedge through its full angular span.

## Emote panel

- A dock item after Mirror and Avatar, in that group.
- A scrolling list of emote definitions (built-in and custom), each showing
  name, colour and what it drives (morph / pose / clip).
- Select an emote, then a wheel slot, to assign it; assigning to a taken slot
  moves the previous instance off the wheel.
- Edit an instance's mappings: add a button combo, or pick or record a hand
  gesture (recording lives in the gesture work).
- Preview: perform the emote on the avatar (visible in the mirror).

## Slices

1. Labelled morph control and starter MMS playback are available. Add morph
   enumeration for authoring.
2. Add `Emote` / `EmoteInstance` components and timed morph playback using
   the reviewed starter set.
3. XR stick settings and input routing, including teleport and snap turn.
4. Mount the existing six-slot MMS wheel in XR and connect the
   open/confirm/cancel gestures. The wheel handles the cursor, selection,
   and analytic partial-annulus highlight.
5. Emote panel in the dock, including browsing, assignment, mappings and preview.
6. Pose and clip emotes, gesture mappings, and network replication.

## Validation

- Headless tests: playback blends in, holds and blends out; conflicts are
  rejected; instances save and load per avatar; morph listing groups
  multi-primitive labels; emote weights compose with blinks and visemes in
  the chosen order.
- XR input tests cover default movement, one 30° snap per deflection,
  rearming after neutral, invalid teleport destinations, and saved settings.
- Wheel input tests cover opening in every direction in wheel mode,
  preserving orbit/turn/off outside that mode, one emote per confirmation,
  and clearing wheel state on controller loss or a setting change.
- Verify the cursor tracks both axes and the halo follows only the selected
  slot, including near the gap where the angular range wraps.
- Headset: wheel readable at arm's length on the Focus 3 and desktop XR; an
  emote with a pose does not fight tracked hands unless it overrides them.

# Task: emotes, emote panel and emote wheel

## Status

The [MMS wheel](../../assets/components/ui/emote_wheel.mms) and
[starter facial presets](../../assets/components/animations/facial_emotes.mms)
are available in the [desktop preview](../../examples/emote-wheel.mms) and
the [Mitten XR mirror demo](../../examples/mitten-emote-mirror.mms).
The wheel opens by default on compatible local XR avatars. The left-stick
teleport mode remains planned. The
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
  The Mitten XR demo uses separate eye, brow, and mouth targets, so its
  mouth can mix an emote with the volume-driven voice input.
- **Poses**: blend a `PoseCapturePose` in over `blend_in`, hold, blend out.
  This is the pose layer from the transition-layers ticket; build on it
  instead of a separate mechanism. Any bones, including tails, ears and
  props.
- **Clips**: play an `Animation` once or while held.
- **Tracking precedence**: AVC's tracked head, eyes and hands win over
  emote-driven bones unless the emote sets `override_tracking`.
- **Networking**: replicate the active emote by name and start time, not
  per-frame bone or morph values. Started 2026-12-06 for the XR wheel's
  facial emotes. The wheel announces each change as a DataEvent on the
  model (`XrEmote_<id>`, `XrEmote_none`). `peer_players` sends the current
  ID on an `avatar.emote` string channel: a burst of four on each change,
  then once a second. The other side plays it on the peer's model
  (VRoid targets; Miku is skipped). This covers every two-player scene built
  on `peer_players`, including Subway Station. The mouth is sent as values
  that go out only while they change: the voice-driven visemes (`mouth.<viseme>`,
  `viseme_aa` today) and the emote's mouth share (`avatar.emote.mouth`). Each
  is sent at most at 20 Hz once it moves past 0.02; when it settles, the
  final value goes out three more times, then nothing until it moves again.
  The peer applies the emote split as the wheel's mixer does: brows and eyes
  at full weight, the emote mouth at the sent share, and their voice through
  the visemes. Start time and timed blends aren't sent yet. Webcam mouth
  tracking will add its visemes to the same list.

### Animation blending

Start with two inputs to a mouth blend. The active emote supplies its mouth
shape and avatar control supplies a volume-driven mouth opening. One slider
sets the voice share from 0 to 1. While an emote plays, the voice uses that
share of its normal gain and the emote mouth uses the remaining share.
Default to 50/50. Clearing the emote returns the voice to its normal gain.
Eye and brow expression targets stay at full weight throughout.

Use this case to establish blend weights, which channels a layer affects,
and how a layer releases control before designing a general animation graph
for additional facial inputs and body pose layers.

## Emote wheel (VR)

### XR stick settings

- Add a left-stick row to the existing Input settings panel. **Move and
  strafe** is the default and uses the current facing-relative movement.
  In **Teleport and snap turn**, up/down initiates forward/backward teleport
  and left/right snaps yaw by 30° once per deflection. Holding the stick
  sideways produces one turn. Returning to neutral rearms it.
- The right stick belongs to the wheel on the active local XR avatar when
  its model has the starter morph targets. Use `emote_wheel(false)` on an
  `InputXRGamepad` or local `XRHand` to opt out and retain existing stick
  behavior. Raw stick events remain available to scene scripts.
- Use the existing [input preferences](../../src/engine/ecs/system/input_settings_system.rs)
  and `InputSettingsChanged` event so both settings persist and stay in sync
  with the [MMS panel](../../assets/components/panels/input_settings_panel.mms).
  Decide how teleport selects a valid landing point and resolves diagonal
  input before implementing that mode.

- Expressions setting (2026-12-19, unbuilt): `InputSettings.xr.expression_stick`
  is `"stick"` (default: the wheel owns the right stick, as before),
  `"grip"` (the stick keeps its Right stick job until the right grip is
  held; letting go of the grip closes an open wheel without playing, via a
  `Cancel` command) or `"off"`. Saved in input-settings.json with the
  others and shown as an Expressions row in the Input settings panel.

### Wheel input

- Any direction past the radial threshold opens the wheel. Release the right
  stick to play the highlighted emote. Choose the same slot again to clear it.
- Losing controller input or changing the active avatar closes the wheel and
  releases the emote. A missing axis sample is distinct from a release.
- Avatars with a volume-driven mouth expose the blend slider alongside the
  wheel. The stand-alone Mitten mirror demo opts out and uses its A/B
  controls and stationary slider.

### Scene-authored pickers

Keep the generic MMS picker as the default when XR emotes are enabled.
Later, allow a scene to supply an MMS picker factory and its emote
definitions. The XR system should keep ownership of stick routing and
deliver open, aim, confirm and cancel to the picker. The scene supplies
the component tree and callbacks for presenting and playing its choices.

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
3. Add the left-stick teleport and snap-turn settings.
4. The default XR path mounts the six-slot wheel on the active avatar and
   handles opening, confirmation, and tracking loss.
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

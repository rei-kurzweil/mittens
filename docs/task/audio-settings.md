# Audio settings and mixer categories

The planned PC and PC VR `AudioSettings` object holds local preferences.
`AudioSystem` owns the playback mixer and supplies mic gain to
[`VoiceSendSystem`](voice-chat-system.md). The real-time mixer applies
playback gains and remains a subsystem of `AudioSystem`.

## Controls and routing

| Control | Applies to |
| --- | --- |
| Mic | Outgoing microphone PCM before voice encoding |
| Voice Chat | Decoded incoming voice |
| Music | Music sources |
| SFX | General sound effects |
| Weapons | Shots, weapon mechanisms, and weapon-specific impacts |
| Vehicles | Engines, drivetrains, and other vehicle sounds |

Give the five playback categories independent gains. A mounted weapon routes
to Weapons while the vehicle engine routes to Vehicles. Untagged playback
routes to SFX. All categories start at unity gain. Keep each source's authored
gain and the distance and pan behavior of its `AudioOutput`. Category gain
adjusts the local mix while proximity continues to vary with each source and
listener.

Create `assets/components/panels/audio_settings_panel.mms` using the existing
settings-panel pattern. Expose the Audio item as `"audio"` through
`player_dock(options.panels)`. Apply changes live and save the preferences
locally. Follow the user-config pattern in `InputSettingsSystem`.

## Mixer integration and validation

Resolve category routing when sources are registered or updated. Pass gain
changes to the mixer in bounded control messages and smooth changes in the
audio callback. Keep per-source effects and spatial gains in the existing
mixing path, with no allocation or blocking locks in the callback. Coordinate
the edits with the [mixer responsibility split](audio-mixer-split.md).

- Play music, general effects, a weapon, a vehicle, and received voice
  together. Each slider changes its own category.
- Check that Mic affects outgoing speech and Voice Chat affects incoming
  playback. Reopen the panel and restart the app to verify saved values.
- Check a moving vehicle and a nearby weapon to verify that volume controls
  retain distance falloff and stereo panning.
- Compare audio-callback time with overlapping sources and many idle sources.

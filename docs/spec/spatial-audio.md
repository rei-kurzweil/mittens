# Spatial audio

Status: phase 1 implemented (unbuilt when written); phases 2 and 3 proposed.
Date: 2026-12-02

Sounds are heard from where they are. The engine does the work; MMS only
places sounds under transforms (which scripts already do) and opts out or
tunes where needed.

## Model

- **`AudioObserver`**: the ears. The local player's rig carries one
  (`rooftop_player.mms`: on the tracked head in XR, on the desktop camera
  otherwise). It takes its position and facing from its nearest transform;
  -Z is forward, +X is right. The last enabled observer registered is the
  one heard through. With none, everything plays flat, exactly as before.
- **`AudioOutput`** is the point in the world. Every source under an output
  shares the output's nearest transform's position. Outputs are spatial by
  default while an observer exists.
  - `AudioOutput.range(min, max)`: full volume within `min` metres,
    inverse-distance falloff past it, fading to silence at `max`
    (defaults 1 and 40).
  - `AudioOutput.flat()`: centred at full volume (own damage cues, UI,
    music, microphone monitoring).
- Sounds that need different positions use different outputs (each pooled
  effect and each gun already has its own).

## Phase 1 (implemented)

Main thread, once per frame after transforms settle
(`AudioSystem::update_spatial`, called from `SystemWorld`):

- Registered outputs and observers are tracked by the audio system
  (`AudioObserver` registers through `RegisterAudioOutput`, routed by
  component type).
- For each output: one cached world-matrix read, then `spatial_gains`
  (`audio_spatial.rs`) gives left and right gains: distance falloff, and
  constant-power panning (unity in the centre, at most 85% toward one ear,
  narrowing to the centre inside `min` so a sound on your own head or hand
  never flips sides).
- Gains go to each of the output's sources over the existing audio queue,
  only when they change by more than 0.005, at most 256 a frame.

Audio thread (`audio_system_fundsp.rs`):

- Each source's mono sample (after its effect chain) is mixed into a stereo
  pair at its gains, gliding to new gains with a ~20 ms time constant. A
  source with no gains mixes 1:1 into both ears.
- Left and right go to the first two device channels; other channels, and
  mono devices, get their average.

Cost: per playing source per sample, one map lookup and four multiplies.
Per frame, one matrix read and a comparison per output, and a message only
for changes.

## Phase 2 (proposed): velocity and Doppler

- Each output's velocity: its nearest `Velocity` ancestor (linear velocity
  rotated to world), or an explicit `AudioOutput.velocity(body)`, or the
  measured change in its world position, smoothed. The observer the same
  way (usually the locomotion `Velocity`).
- Doppler: pitch ratio from the closing speed along the line between them,
  `(343 + v_observer) / (343 - v_source)`, clamped and smoothed, scaled by
  `.doppler(amount)`. Clips need a fractional cursor with interpolation
  (they advance one frame per sample today); oscillators scale frequency.
- Positions extrapolated by velocity between frames on the audio thread,
  which also hides network jitter for synced objects.
- Nested motion (a gun on a turret on a truck) sums `Velocity` layers up
  the ancestor chain.

## Phase 3 (proposed)

- `.cone(inner, outer, outer_gain)`: louder along the output's -Z.
- `.air()`: low-pass with distance. Far-ear delay (up to ~0.6 ms) and head
  shadow for front/back cues.
- HRTF for the nearest few outputs, occlusion through walls (raycast
  low-pass), a shared reverb send.
- Replace the per-sample hash-map walk over sources with a flat list of
  playing voices (see
  [the mixer split ticket](../task/audio-mixer-split.md)).
- The Android renderer's audio path needs the same stereo stage.

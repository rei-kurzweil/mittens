# Split the audio mixer out of audio_system_fundsp.rs

Date: 2026-12-02

Status: proposed (AGENTS.md: the file is ~1,500 lines and spatial audio
added to it).

## Why

`src/engine/ecs/system/audio_system_fundsp.rs` holds four responsibilities:

1. the fundsp oscillator backend (`fundsp_backend`: units, voices);
2. the audio-thread state and queue protocol (`SynthRtState`,
   `AudioQueueItem`, `AudioOp`, gates, transport);
3. the effect graph (`RtAudioGraph`, `process_graph_node`, filters,
   limiter);
4. the per-buffer render loop and source mixing (`render_buffer`,
   `render_sample_from_*`, spatial ear gains).

Spatial audio (docs/spec/spatial-audio.md) phase 2 adds Doppler (a
fractional clip reader) and phase 3 adds per-source filters and delays,
all in (4).

## Proposed split

- `audio_rt_protocol.rs`: queue items, ops, transport and gate state.
- `audio_rt_graph.rs`: the effect graph and its node processing.
- `audio_rt_mixer.rs`: `render_buffer` and source mixing, with spatial
  gains (already in `audio_spatial.rs`) applied there. This module is a
  subsystem of `AudioSystem` and is the planned home for
  [playback category gains](audio-settings.md) and
  [streamed PCM mixing](../spec/audio-sources.md#51-streaming-pcm-proposed).
- `fundsp_backend` stays where it is or moves to `audio_fundsp_backend.rs`.

## Performance constraints

- No allocation, locking or dynamic dispatch added on the audio thread.
- Replace the per-sample `HashMap` walk over every registered source with a
  flat list of playing voices (indices into stable storage), updated on
  enable/disable messages: idle sources then cost nothing per sample, which
  matters on the XR2.
- Keep the per-source effect chain as today (precompiled node arrays).
- Resolve playback categories with source state and keep category gain reads
  in real-time storage. Pull stream PCM from bounded queues and preserve the
  existing batched buffer render path.

Update 2026-12-18: voice slice 1 added streamed sources to (2) and (4)
(`RtStream`, `RegisterStream`/`DropStream`, `render_sample_from_streams`,
priming once per buffer). They belong in `audio_rt_protocol.rs` and
`audio_rt_mixer.rs` with the rest.

## Validation

- Existing audio tests (`cargo test --lib audio`), the pistol and Sakura
  animation tests (shot audio scheduling), and a listening check: the
  laser pistol, plasma rifle, rocket launches and damage cues in
  `minimal-town.mms` with two peers.
- Compare audio-callback time before and after with many registered but
  idle clips (one per pistol and rifle in the town).
- Exercise overlapping vehicle, weapon, and streamed voice sources. Check
  callback time and underruns while category gains change and sources move.

## Clip LOD integration

Split clip asset registration and decode delivery from output graph and spatial
routing in `audio_system.rs`. Keep the selected recording for the next trigger
and the active recording together on the real-time clip voice. Resolve LOD
thresholds on the main thread so the callback can fetch PCM directly without
walking the ECS or allocating a new voice at trigger time.

Move playable source resolution out of `intent_executor.rs` alongside audio
intent translation. Preserve scoped targeting and animation lookahead timing.
Validate file-backed and LOD-backed clips, scheduled starts, changes during
playback, and callback time with many dormant variants.

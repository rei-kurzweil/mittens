# PC VR voice chat

The first planned implementation uses the PC audio devices available through
CPAL, including the devices used by an ALVR session. Standalone Android audio
has its own capture, playback, permission, and lifecycle work.

## Runtime ownership

| Owner | Responsibility |
| --- | --- |
| `AudioInputSystem` | Owns CPAL capture. An active voice consumer gets a bounded PCM queue from the existing input stream. |
| `VoiceSendSystem` | Owns one send worker per playing process. Reads microphone PCM, converts it to the encoder format, applies mic gain and transmit policy, encodes local speech once, and sends the encoded packets to the selected peers. |
| `VoiceReceiveSystem` | Owns one receive worker per playing process. Receives voice datagrams and maintains a jitter buffer, decoder, and PCM playback queue per incoming stream. |
| `VoiceChatSystem` | Uses the multiplayer roster to manage voice connections and stream lifetimes. Owns transmit enable, mute, and eventually push-to-talk and voice activation. |
| `AudioSystem` | Pulls decoded PCM from `AudioStream` sources into the existing real-time mixer. Uses the remote avatar's position for spatial playback and applies the local Voice Chat gain. |

The send and receive workers can share a dedicated voice UDP socket. The send
worker owns writes and the receive worker owns reads. Each direction has its
own scheduling and bounded work. The sender encodes once even when sending to
several peers. The receiver keeps state per speaker on the same worker.

Capture callbacks publish PCM through bounded queues. Playback callbacks pull
PCM through bounded queues. Codec and socket work runs on the workers. Session
events and UI controls can use the existing signal queue. The media path
continues independently of scene ticks, render hitches, and clip loading. The
Symphonia worker remains responsible for decoding complete clip assets.

Both the playing host and the joining client run the same voice workers. In
the first two-player scene, the session supplies the roster and the players
exchange voice directly. A future server relay can forward compressed packets
while each listener decodes and spatializes locally.

## Implementation slices

1. Verify Opus with prerecorded speech and a local encode/decode loopback.
   Start with mono 48 kHz, 20 ms frames, and a target of 24–32 kbit/s for
   measurement. Connect the existing microphone capture to the send worker
   and feed decoded PCM into an [AudioStream](../spec/audio-sources.md#51-streaming-pcm-proposed)
   for an explicit local headphone playback test.
2. Run voice between the PC host and one joining client with explicit transmit
   enable and mute. Use stream identity, packet sequence, and media timestamps
   with bounded receive buffering, loss handling, and join/leave teardown.
   Keep packet timing on the media path. Compare a 45 Hz datagram batch against
   sending each 20 ms Opus frame immediately.
3. Expose push-to-talk and voice activation in MMS, with threshold tuning,
   hysteresis, and a short release interval. Evaluate bounded pre-roll for word
   starts. Define how deliberate silence or mute advances the media timeline
   and takes effect at playback.
   The dock controls and category gains are tracked in
   [Audio settings](audio-settings.md).

## Slice 1 status (2026-12-18, unbuilt on the authoring machine)

Implemented behind the `voice` cargo feature (on with `desktop`; `opus` 0.4
builds libopus 1.6 from source with cmake):

- `src/engine/ecs/system/voice/`: `codec.rs` (mono 48 kHz, 20 ms, 24 kbit/s
  VoIP Opus, fixed-size `VoicePacket` with stream id, sequence and 48 kHz
  timestamp, streaming linear resampler), `send.rs` (`VoiceSendSystem`, its
  worker and `Framer`), `receive.rs` (`VoiceReceiveSystem`, its worker and the
  per-stream `Speaker`: decoder reset on a new stream id, concealment of up to
  5 lost frames, late and duplicate drops, a 120 ms playback bound), and
  `mod.rs` (`VoiceChatSystem`). The send and receive systems each run one
  worker thread; they wake every 5 ms. In slice 1 a packet ring buffer joins
  them in place of the socket.
- `AudioInputSystem::set_pcm_tap` / `take_pcm_tap`: the capture callback
  pushes mono PCM at the device rate into a 0.5 s queue next to its amplitude
  work. A tap-only capture counts frames to show it is alive.
- `AudioStream` (component, `StreamSource` graph node, mixer source); see
  [streaming PCM](../spec/audio-sources.md#51-streaming-pcm-proposed).
- `AudioStream.voice_loopback(input)` in MMS starts the loopback;
  `voice_loopback = true` in `examples/dreams-of-fountains.mms` turns it on.
  While it runs the console prints a `[Voice] loopback:` line every 2 s with
  packets/s, kbit/s, encode and decode time per frame (mean and worst), lost
  and late packets, drops (mic, outlet, latency), playback queue and
  underruns.
- Tests in `voice/tests.rs`: Opus round trip on a voiced signal, concealment,
  resampler rates, the speaker's gap/late/latency handling, framer numbering,
  and both workers end to end. `prerecorded_speech_round_trip` (ignored; set
  `MITTENS_VOICE_WAV`) measures a real recording and writes
  `docs/.debug/voice-loopback.wav`.

Still open in slice 1: run it, record the numbers here, and listen for
quality. Mouth-to-ear latency is not measured yet (capture block, a 5 ms
send poll, 20 ms framing, 60 ms prime).

## Slices 2 and 3 status (2026-12-18, unbuilt on the authoring machine)

- `VoiceChat.from(input)` (`src/engine/ecs/component/voice_chat.rs`) turns
  voice on for the session. `VoiceChatSystem` (`voice/mod.rs`) reconciles
  each frame: it starts the workers only while a loopback stream exists or
  the session has peers, taps the microphone only while the send worker
  runs, binds the voice socket (host 7015, clients 7016, `.ports`) and
  keeps it across worker restarts and peer id changes, and hands each
  `AudioStream.voice(peer_id)` producer to the receive worker.
  `MultiplayerSystem::media_peers` supplies the roster with addresses.
- Wire (`codec.rs`): 20-byte header (magic `MV`, version 1, flags, then
  sender peer id, stream id, sequence, 48 kHz timestamp as little-endian
  u32) and the Opus payload; one frame per datagram, sent as it is encoded.
  The 45 Hz batch comparison is still open.
- Timeline: the sequence counts sent packets, so a gap is loss; the
  timestamp advances for every captured frame, sent or not, so a pause in
  speech is a timestamp jump with no gap. A receiver doesn't conceal a
  pause; the playback queue runs dry and re-primes (60 ms) at the next
  word.
- Send gate (`send.rs`, `VoiceGate` atomics shared with the component):
  open, push-to-talk (`set_talking`), voice activation (opens at
  `threshold` RMS, default 0.02; closes below 60% of it), a release
  (`release_ms`, default 300) after speech or the key stops, mute over
  everything, and a 40 ms pre-roll sent when sending starts. Held frames
  aren't encoded.
- Receive (`receive.rs`): one `Speaker` per peer, created when a stream
  plays that peer (otherwise packets aren't decoded); a 3-packet reorder
  window that waits at most 40 ms for a missing packet before concealing
  it; up to 5 concealed frames per gap, larger gaps restart the decoder;
  late and duplicate drops; 120 ms playback bound. The socket read blocks
  up to 5 ms, so a datagram is handled as it arrives. The host relays each
  client's datagrams to the other clients; only roster addresses are
  accepted.
- Scene: `examples/fountain-night-multiplayer.mms` (M mutes on desktop) with
  `peer_players({ voice = true })`.
- Tests: wire round trip, activation modes, pre-roll and held frames,
  reordering, gap concealment, stale flush, voice over localhost UDP between
  two peers, host relay and roster filtering.

Still open: measure on the PC host and client and over ALVR (latency,
CPU, loss), the batch comparison, clock drift over long sessions, a
band-limited resampler, waking the send worker on capture rather than
polling, per-category gain ([audio settings](audio-settings.md)), Opus DTX
and in-band FEC, and Android capture and playback.

Field checks (2026-12-18): built on the PC; documentation and voice unit
tests pass. Slice 1 loopback in dreams-of-fountains sounded fine by ear
(stats lines not yet recorded). Next: host and client on one machine, then
two machines, then ALVR.

## Scenes and the voice button (2026-12-19, unbuilt)

Radio Tower, Radio Morning and Radio Morning Simple have voice chat
(`VoiceChat.from(microphone)` and `peer_players({ voice = true })`), as
fountain-night-multiplayer does. `network/voice_controls.mms` binds the
voice button in all four: X on the left controller (free in these scenes)
and M on the keyboard. `InputSettings.voice.button()` (saved, a Voice chat
row in the Input settings panel) chooses `"mute"` (voice activation, a
press mutes or unmutes; the default) or `"push_to_talk"` (sends only while
held). Changing it applies at once and unmutes.

## Validation

- Measure encode and decode CPU time, datagrams per second, queue age,
  underruns, and mouth-to-ear latency. Compare immediate sends and batching
  on the same input and network conditions.
- Exercise packet loss, duplicates, reordering, simulated render hitches,
  and several simultaneous speakers. Check that receive load leaves the
  outgoing cadence intact.
- Verify that mute overrides activation, disconnected streams stop playing,
  and repeated join/leave cycles release worker and playback resources.
- Check the PC path with a local host and joining client, then the PC VR setup over
  ALVR. Use prerecorded input for repeatable timing checks.

See [voice transport design](../draft/typed-telemetry-mms-bindings.md#planned-voice-transport)
for the wire and packet timing decisions.

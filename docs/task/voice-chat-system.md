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

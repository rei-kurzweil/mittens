# Audio Sources (｡♥‿♥｡)

Status: Spec draft; Action-based triggering sections are superseded by the 0.7 executable
keyframe model.
Date: 2026-05-16

Current timed authoring calls `MusicNote.*(..., source_handle)` or live source methods inside
`Keyframe.at(...) { ... }`. Any `ActionComponent`, `Action { ... }`, or `Action.*` examples below
are retained only as historical design context.

Unified vocabulary for sound-producing nodes in the audio graph. Covers
oscillators, PCM clips, and live audio inputs under one umbrella term so
triggering, scheduling, and graph wiring can be described once.

Supersedes the source-naming portion of:

- [docs/draft/audio_decoding_thread.md](../draft/audio_decoding_thread.md)
- [docs/task/audio-clip-terminology-and-effect-consolidation.md](../task/audio-clip-terminology-and-effect-consolidation.md)

---

## 1. Terminology

| Term | Meaning | Layer |
|---|---|---|
| `AudioSource` | Umbrella: any graph node which supplies audio samples | architecture |
| `AudioOscillator` | Procedural synthesized source | ECS + MMS |
| `AudioClip` | PCM-backed playable source | ECS + MMS |
| `AudioInput` | Live host/device PCM source | ECS + MMS |
| `AudioStream` | Planned continuous source fed with PCM chunks | ECS + audio runtime |
| `AudioOutput` | Sink / root output node | ECS + MMS |
| `AudioEffect` | Signal-processing node in the graph | ECS + MMS |
| `AudioClipAsset` | Decoded PCM data in `AudioAssets` registry | engine-internal |
| `MusicNote` | Trigger payload: pitch / velocity / duration | engine + animation |

Rule: avoid "sample" as a public term. "Sample" means a single PCM value or a
verb, never an authored node.

---

## 2. Source variants

| Variant | Component | Backing data | Notes |
|---|---|---|---|
| Oscillator | `AudioOscillatorComponent` | none (synthesized) | gate-driven |
| Clip | `AudioClipComponent` | `AudioClipAsset` in `AudioAssets` | cursor-driven |
| Input | `AudioInputComponent` | live CPAL capture runtime | continuous; compiled as `AudioGraphNodeKind::InputSource` |

All three connect to an `AudioOutputComponent` ancestor to be included in the
compiled DSP graph. Detached sources stay silent. A detached `AudioInput` may
remain active while an explicit non-graph consumer such as `Visemes` references
it; that does not make it audible.

### Distance-selected recordings

A bare `AudioClip` takes its recordings from a direct `LOD` child. Callers
play the parent clip as usual. The clip directly in the LOD body supplies the
near recording, and each `LOD.level(distance)` may supply one replacement.

```mms
let sound = AudioClip {
    LOD {
        AudioClip.wav("assets/audio/impact-near.wav")
        LOD.level(15) { AudioClip.wav("assets/audio/impact-far.wav") }
    }
};
```

Selection uses the spatial output's distance from the active `AudioObserver`
and the LOD's hysteresis. Flat outputs and outputs without a listener use the
near level. A file on the parent supplies a default when the near level is
empty. An empty distance level leaves a play request silent. Each play keeps
the recording selected at onset as the spatial gain continues to update.

The input component is itself the authored source. There is no separate
`AudioInputSource` wrapper. See
[audio input and visemes](audio-input-and-visemes.md) for capture, analysis,
thread, and MMS contracts.

---

## 3. Unified trigger intent for playable sources

One intent triggers playable `AudioSource` variants (`AudioOscillator` and
`AudioClip`):

```rust
IntentValue::AudioSchedulePlay {
    component_ids: Vec<ComponentId>,
    beat_offset: f64,
    beat_context: Option<f64>, // set by AnimationSystem during lookahead
    note: Option<MusicNote>,   // pitch/velocity/duration when meaningful
    gain: Option<f32>,         // generic playback gain
    rate: Option<f32>,         // generic playback rate (clips)
    duration: Option<f64>,     // generic stop-after; overrides note.duration
}
```

Naming rationale: "play" is source-agnostic. "note" is oscillator-flavored.
`MusicNote` remains the payload shape when pitch/velocity/duration apply.

`AudioInput` is continuous and does not respond to `AudioSchedulePlay`.
Component/consumer lifecycle controls capture, while ordinary graph gates and
effects control an attached input's audible monitoring path.

Deprecated (oscillator-specific, to be folded in):

- `OscillatorScheduleSetNote`
- `OscillatorScheduleMusicNote`

---

## 4. Per-variant trigger semantics

| Field | Oscillator | Clip | Input |
|---|---|---|---|
| `note.pitch` | sets oscillator frequency | maps to playback rate (resample) | not applicable |
| `note.velocity` | sets gain | scales gain | not applicable |
| `note.duration` | gate ON, then gate OFF after duration | stop playback after duration | not applicable |
| `gain` (generic) | overrides velocity gain | overrides velocity gain | not applicable |
| `rate` (generic) | ignored (use pitch) | playback rate; overrides note.pitch mapping | not applicable |
| `duration` (generic) | overrides note.duration | overrides note.duration | not applicable |
| no `note`, no fields | gate ON indefinitely | play from cursor=0 to end | not applicable |

Trigger always resets clip cursor to 0 unless `AudioTriggerMode` says
otherwise (see clip component).

---

## 5. ECS / runtime boundary

Authored components and compiled runtime nodes are allowed to diverge.

| Authored (ECS / MMS)       | Compiled (RT / DSP) |
|---|---|
| `AudioOutputComponent`     | output sink node |
| `AudioOscillatorComponent` | oscillator DSP node |
| `AudioClipComponent`       | `AudioClipPlayer` (cursor + asset ref) |
| `AudioInputComponent`      | `InputSource` (capture queue consumer) |
| `AudioEffectComponent`     | per-kind internal effect node |

`AudioGraphCompiler` owns the lowering. Authored components are scene
vocabulary; runtime structs are chosen for DSP efficiency.

### 5.1 Streaming PCM (proposed)

`AudioStream` is a continuous source in `AudioSystem`. A producer pushes
interleaved PCM in a declared channel layout and sample rate through a bounded
queue. The audio callback pulls device-ready frames directly from the queue
and renders silence on underrun. Format conversion takes place outside the
callback. Apply the same source effects, category gain, and spatial routing
used by the rest of the playback mixer.

The stream has one producer for its lifetime. Removing or replacing a source
retires its queue so an old producer cannot write into a replacement stream.
Queue capacity is measured in frames, with a finite latency budget and
observable underruns and overruns. The producer uses nonblocking writes, and
the receive path discards stale audio after overload so playback resumes at
the current playout position.

The current Symphonia worker decodes compressed input packet by packet and
delivers the entire converted clip as one completion. The planned
[`VoiceReceiveSystem`](../task/voice-chat-system.md) decodes Opus on its own
worker and feeds PCM as chunks become ready. The same PCM source can support
future producers such as streamed music.

First implementation (2026-12-18, voice slice 1): `AudioStream` compiles to
`StreamSource` and carries mono f32 at the playback rate; producers resample
before pushing. `AudioSystem` opens the queue (0.5 s) during the graph rebuild
once the output stream is up and hands out the producer
(`take_opened_streams`). The callback waits for 60 ms of queued audio before
playing, and again after running dry, counting each underrun. The voice
receive worker bounds the queue at 120 ms by dropping whole frames. Category
gain waits for [audio settings](../task/audio-settings.md).

---

## 6. Trigger payload vs config component (｡•̀ᴗ-)✧

`MusicNote` (the struct) is doing two unrelated jobs today. The spec separates them:

| Role | Carrier | Lifetime | Read by |
|---|---|---|---|
| Trigger payload | `IntentValue::AudioSchedulePlay.note` | per-fire | source at trigger time |
| Default tuning | `AudioOscillatorComponent.frequency` (or similar field) | persistent | DSP at compile/init |

### 6.1 How animation triggers audio (today)

```text
KeyframeComponent
  └── ActionComponent { signal: IntentValue::OscillatorScheduleMusicNote { note, ... } }
                                                                          ▲
                                              MusicNote lives inline here ┘
```

The action carries the note. The keyframe owns the action. `AnimationSystem`
emits the intent at the keyframe's beat (with lookahead for audio). Nothing
in this path reads `MusicNoteComponent`.

### 6.2 What `MusicNoteComponent` actually does

`MusicSystem::apply_music_note_to_oscillator` walks an oscillator's subtree,
finds the first `MusicNoteComponent`, converts the note to Hz, and writes it
into the oscillator's `frequency` field once (gated by `music_note_applied`).

That is a one-shot **initial-tuning setter**, not a trigger. It is also not
parallel to `ActionComponent` — actions trigger over time, this just sets a
default at init.

### 6.3 Recommendation: `MusicNoteComponent` stays, semantics change

`MusicNoteComponent` keeps its component status but stops being an
init-time tuning setter. New role: authored trigger that emits
`AudioSchedulePlay`, with its target resolved by the enclosing
`MusicContext` (or explicit constructor ref, or topology — see §6.6).

Conceptual mapping:

```text
old: MusicNoteComponent → MusicSystem::apply_music_note_to_oscillator
                          → mutates AudioOscillatorComponent.frequency at init

new: MusicNoteComponent → has .play() method + optional play_on_attach trigger
                          → emits IntentValue::AudioSchedulePlay { note, targets }
                          → targets resolved per §6.6 precedence
```

Why keep it as a component:

- the MMS surface is already `MusicNote.C(4, 1.0)` and authors expect a
  component-shaped thing they can attach, inspect, address, animate
- `.play()` / `play_on_attach()` / pre-authored `target(...)` config all
  need a stable place to live — a component is that place
- `MusicContext` resolution needs to find notes by walking the tree; that
  only works if notes are components
- editor/inspector already enumerates components

What changes:

- `MusicSystem::apply_music_note_to_oscillator` is **removed** — no more
  subtree walk, no more `music_note_applied` flag, no more silent
  retuning of `AudioOscillatorComponent.frequency`
- `MusicNoteComponent` gains a `target` field (resolved component ref),
  a `scheduled_beat` field (optional), and a `play_on_attach` flag
- `Component::init` for `MusicNoteComponent` checks `play_on_attach` and
  emits `AudioSchedulePlay` if set
- a new `.play(beat?, source?)` method on the component binding emits
  `AudioSchedulePlay` on demand (per §6.4)

`AudioSchedulePlay.note` is the only `MusicNote` value carrier at runtime.
The two-roles-same-name problem from §6.2 is resolved by removing the
init-time tuning role; the component's only job now is "trigger a note".

### 6.4 Firing model

Three ways an authored `MusicNote` can fire:

| Mode | MMS shape | Fires when |
|---|---|---|
| Play on attach | `MusicNote.C(4, 1.0) { play_on_attach() }` | source attaches to graph |
| Manual | `let note = MusicNote.C(4, 1.0); ...; note.play()` | `.play()` is called |
| Scheduled | `note.play(beat)` (optional `f64`) | transport reaches `beat` |

Default is **silent** — no `play_on_attach`, no `.play()` call → nothing
fires. This matches the "no parent keyframe, no implicit firing" rule and
keeps authored intent explicit.

#### `.play()` signature

```text
note.play(scheduled_beat?: f64, audio_source?: SourceRef)
```

Both params are optional and may be supplied at the call site **or**
pre-authored on the component at registration / definition time (see
§6.4.1). Call-site values override pre-authored defaults.

Full resolution precedence (covers both params, plus context/topology
fallbacks for `audio_source`): see §6.6.

#### 6.4.1 Pre-authored defaults

A `MusicNote` can carry its target and scheduled beat as part of its
authored definition, not just at the `.play()` call:

```mms
let kick = MusicNote.C(2, 0.5) {
    target("bass")              // pre-bound voice (resolves via §6.6)
    at_beat(transport.next_bar()) // pre-scheduled default
    play_on_attach()             // optional firing trigger
}

kick.play();                    // uses target=bass, beat=next_bar
kick.play(transport.beat()+2);  // overrides beat only
kick.play(8.0, lead_osc);       // overrides both
```

This matches the broader MMS pattern: builder-body sets persistent
config, methods on the live binding override per-call.

Desugaring sketch:

```text
MusicNote.C(4, 1.0) { target("lead") play_on_attach() }
  ↓
Action {
    trigger = OnAttach
    signal  = AudioSchedulePlay { targets = [<lead from context>], note = C4 }
}

note.play()  // pre-authored target="lead", at_beat=t0
  ↓
emit IntentValue::AudioSchedulePlay {
    targets      = [<lead>],
    note,
    beat_context = Some(t0),
    beat_offset  = 0,
}

note.play(beat, source)  // both overridden
  ↓
emit IntentValue::AudioSchedulePlay {
    targets      = [source],
    note,
    beat_context = Some(beat),
    beat_offset  = 0,
}
```

`beat_context` is the absolute beat — same field `AnimationSystem`
already sets during keyframe lookahead.

### 6.5 Transport access from MMS

For `note.play(beat)` to be useful, MMS needs to read the transport's
current bar/beat so authors can write things like "play on the next
downbeat" or "play 2 beats from now".

Proposed surface (names provisional):

```mms
transport.beat()          // current global beat, f64
transport.bar()           // current bar index, integer
transport.beats_per_bar() // time signature numerator
transport.bpm()           // tempo
transport.next_bar()      // beat number of next bar start
transport.next_beat()     // beat number of next whole beat
```

Backed by the existing audio/clock transport (see `audio_transport` /
`Clock` systems). Read-only from MMS for now; transport mutation stays in
engine-driven systems.

Example:

```mms
let kick = MusicNote.C(2, 0.5);
kick.play(transport.next_bar());   // schedule on next downbeat
kick.play(transport.beat() + 4.0); // schedule 4 beats from now
```

Open sub-question: does MMS access transport as a global (`transport.x()`)
or via an injected handle bound at scene load? Global is simpler;
injected handle is friendlier to multi-transport setups if those ever
exist.

### 6.6 Associating a note with an `AudioSource` — `MusicContext` wrapper

Rule: **a `MusicNote` must always resolve to a source**. There is no such
thing as a free-floating note. The question is just where the binding
lives.

Primary mechanism is a **`MusicContext`** wrapper that declares the
available sources for any scope containing notes. Bare construction with
an explicit source ref is the escape hatch.

#### a) `MusicContext` — voices/tracks model

```mms
MusicContext {
    voices {
        bass  = bass_osc
        lead  = lead_osc
        kick  = kick_clip
    }

    Animation {
        Keyframe(0.0) { Action { signal = MusicNote.C(2, 0.5, "bass") } }
        Keyframe(0.5) { Action { signal = MusicNote.E(4, 0.25, "lead") } }
        Keyframe(1.0) { Action { signal = MusicNote.C(2, 0.5, "kick") } }
    }
}
```

Resolution rules inside a `MusicContext`:

| Note construction | Resolves to |
|---|---|
| `MusicNote.C(4, 1.0)` | voice `0` (first declared) |
| `MusicNote.C(4, 1.0, "lead")` | named voice from `voices {}` |
| `MusicNote.C(4, 1.0, 2)` | voice index `2` (shorthand) |
| `MusicNote.C(4, 1.0, some_ref)` | explicit component ref (overrides context) |

Named refs are preferred over integer indices — reordering `voices {}`
won't silently reassign every note. Integer is shorthand for quick
prototyping.

The wrapper isn't `Animation`-specific. It wraps **any keyframe- or
note-bearing scope**, including manual `note.play()` chains. A
`MusicContext` may contain animations, raw actions, or `let`-bound notes
played later by other code.

#### b) Inline child of source (no context)

```mms
AudioOscillator {
    MusicNote.C(4, 1.0) { play_on_attach() }
}
```

Still works. Desugar walks up: nearest `AudioSource` ancestor wins, no
context needed. This is the "one sound, one source" shortcut.

#### c) Bare construction with explicit ref (no context)

```mms
let note = MusicNote.C(4, 1.0, my_osc);
note.play();
```

Third argument is required when there's no enclosing `MusicContext` and
no source ancestor. Compile error otherwise.

#### Resolution precedence

Unified for both `audio_source` and `scheduled_beat`. Call-site always
wins; whatever shows up in `.play(...)` overrides construction.

| Rank | Source of value | Example |
|---|---|---|
| 1 | `.play(...)` call-site arg | `note.play(8.0, lead_osc)` |
| 2 | Pre-authored default in note body | `MusicNote.C(...) { target("bass") at_beat(4.0) }` |
| 3 | Constructor positional arg | `MusicNote.C(4, 1.0, "bass")` |
| 4 | Enclosing `MusicContext` voice 0 (source only) | first entry in `voices {}` |
| 5 | Nearest `AudioSource` ancestor (source only) | parent topology |
| 6 | For `audio_source`: compile error<br>For `scheduled_beat`: fire immediately (`beat_offset = 0`) | — |

Notes:

- ranks 2 and 3 are both construction-time. Using both for the same
  field is a conflict — compile error. Pick one style per note.
- ranks 4 and 5 apply only to `audio_source`. `scheduled_beat` has no
  topological default; absence just means "now".
- ranks 1 and 2 always override 3, 4, 5. There is no "merge" — higher
  rank fully replaces lower.

#### Error case

```mms
let bare = MusicNote.C(4, 1.0);  // no context, no ancestor, no ref
bare.play();                     // compile error: unresolved voice
```

#### Fan-out

`AudioSchedulePlay.targets` stays `Vec<ComponentId>`. Authoring sugar for
fan-out can come later (`MusicNote.C(4, 1.0, ["bass", "lead"])` or a
voice group declared in the context).

#### Why a context wrapper

- matches how musicians/composers already think (tracks/voices)
- removes per-note source plumbing in the common case
- one place to swap instruments (change the voice binding, every note
  follows)
- inspector/editor has a natural unit to show: "this context's voices"
- `let`-bound notes work without `.on()` ceremony

### 6.4 Payload shape lock for `AudioSchedulePlay`

Given §6.3, the intent payload stays hybrid as drafted in §3:

- `note: Option<MusicNote>` when pitch/velocity/duration semantics apply
- generic `gain` / `rate` / `duration` for source-agnostic playback overrides

No `MusicNoteComponent` lookup is involved in trigger dispatch.

---

## 7. Remaining open items (deferred)

- `AudioEffectComponent` consolidation — see terminology task doc §6
- loudness normalization policy — see decode/convert/normalize split task doc
- MMS sugar shape for oscillator default tuning (post §6.3)

---

## 8. Related docs

- [docs/draft/audio_decoding_thread.md](../draft/audio_decoding_thread.md) — decode thread + AudioAssets
- [docs/task/audio-clip-terminology-and-effect-consolidation.md](../task/audio-clip-terminology-and-effect-consolidation.md) — terminology + effect consolidation
- [docs/task/audio-decode-convert-normalize-split.md](../task/audio-decode-convert-normalize-split.md) — decode/convert/normalize layering
- [MMS signal guide](../how_to/guide/signals.md) — intent/event model and current MMS exposure

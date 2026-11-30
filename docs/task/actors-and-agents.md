# Actors, players and agents

Date: 2026-11-30

Status: planning. Nothing implemented yet.

## Why

- Interceptor's NPCs are always Mitten (`avatar = "mitten"` in `spawn_one`,
  `shared_npc` and the puppet). The avatar picker only changes the local
  player. There is no record of who uses which avatar, so player Miku against
  two CPU Mikus can't be set up.
- The avatar panel should show a chip for every participant under the avatar
  it uses ("Player", a peer's name, "CPU 1", …) and let any of them be
  reassigned.
- Later: NPC dialog and decisions from a local LLM (an OpenAI-style endpoint,
  e.g. Gemma e4b with a 16k context in about 4 GB of VRAM beside Mittens and
  SteamVR) or from an external orchestrator. None of this is required to use
  actors.

## Model

- **`Actor`**: anything that takes part in the scene. Label, avatar, team,
  roster order, owner, current body (a `ComponentRef` set when the body
  changes, never resolved per frame) and an `ActorChanged` signal. The panel,
  spawners and hit attribution use only this.
- **`Player`**: an Actor driven by a person at this machine (the software's
  interface to a biological agent).
- **`Agent`**: an Actor whose decisions come from software:
  - `Agent.script()`: scripted behaviour (today's `mitten_antagonist`);
  - `Agent.neural(endpoint)`: Mittens runs the LLM loop;
  - `Agent.external()`: an outside orchestrator drives it over REST on the host.
- **Replica**: an Actor owned by another peer (a remote player, or a client's
  copy of a host's agent). Driven by replication script, so it is neither a
  Player nor an Agent. `represents("player" | "agent")` keeps the panel's chip
  kind.

```
Player.local().label("Player").avatar("miku") {}
Agent.script().label("CPU 1").avatar("miku") {}
Actor.replica(peer_id).represents("player").label(name).avatar("mitten") {}
query_all("actor")   // everyone, including replicas
query_all("player")  // humans at this machine
query_all("agent")   // agents this machine runs
```

### Control layers

Each source fills a different level; the actor turns it into body motion:

```
intent   (LLM / external: a goal every few seconds)
  → skills   (scripted, long-running: fetch_weapon, take_cover, wave)
    → targets  (move-to, look-at, aim-at, hand poses; irregular rate)
      → motion   (interpolate, extrapolate, smooth; every frame, engine)
        → body     (locomotion, IK, animation, secondary motion)
```

- `ActorInput` channels: `sampled()` (jitter buffer, lerp/slerp,
  short extrapolation) for replicas and players; `target()` (spring) and
  `planned(paths)` for agents. Runs in the engine, not the interpreter.
- Skills are named, long-running script behaviours with start, finish and
  interrupt. LLM tools are skills: the tool result returns when the skill
  ends, not when it starts. `advance_movement`'s hard-coded priority order
  becomes a replaceable policy.

### ContextWindow (LLM agents)

```
ContextWindow.limit(16384).reserve_compaction(1500) {
    ContextSection.system("...")
    ContextSection.tool_protocol()
    ContextSection.tools()                 // from the agent's skills
    ContextSection.app().max_tokens(800)   // scene state from scripts
    ContextSection.delegated().max_tokens(1200)  // sub-agent results
    ContextSection.history().keep_last(16)
}
```

Stable sections first for prompt-cache reuse; `usage()` per section;
tokenisation via the endpoint's `/tokenize`, estimated otherwise. Tool calls
are checked against their schema, repaired locally where cheap (JSON, names,
types), then re-prompted up to `repair_attempts`. Requests are asynchronous
over the existing HTTP machinery and serialised per endpoint.

## Slices

1. **Actor components.** `Actor`, `Player.local()`, `Agent.script()`,
   `Actor.replica()`; `ActorChanged`; bindings in
   `src/scripting/component_bindings/`; MMS round-trip tests.
2. **Interceptor CPU agents pick the NPC avatar.** Pedestals add and remove
   agents; spawn reads `agent.avatar()`; an avatar change respawns the slot;
   the peer's puppet matches via the slot link.
3. **Avatar panel chips.** An actor row to select who you're choosing for,
   avatar cards with stacked chips (`Text.sdf(true)`). Player Miku vs two CPU
   Mikus becomes a two-click setup.
4. **Replicas.** Remote players from peer joins; host agents as replicas on
   clients; client picks for CPUs go to the owner. Save and reload the roster.
5. **`ActorInput` channels.** Move remote poses and NPC puppets onto sampled
   channels; compare smoothness and CPU cost with the current network code.
6. **Skills.** `mitten_antagonist` behaviours as named skills; the script
   brain calls them through a policy.
7. **`ContextWindow`.** Sections, budgets, ordering, `usage()`; prompt
   assembly tests without a model.
8. **`LlmEndpoint` + `Agent.neural`.** OpenAI chat completions, one request
   in flight, tests against a fake `HttpServer`; skills as tools.
9. **Tool checking and repair; NPC dialog** (speech bubbles replicated to
   peers).
10. **Compaction, delegation (squad coordinator from
    `npc-mitten-squads.md`), `Agent.external()` REST API.**

## Constraints

- No per-frame `ComponentRef` resolution; `body` is set on change.
- Interpolation and smoothing run in the engine; scripts push samples and
  targets.
- LLM requests never block a frame; host or server only, results replicate
  as ordinary events.

## Validation

- Slice 1: round-trip and signal tests; `cargo build --release` and
  `cargo test --release --lib` with the same failure set.
- Slices 2–3: interceptor with player Miku and two CPU Mikus in headset; the
  peer sees the same avatars.
- Slice 5: interceptor CPU profile and a two-machine session.

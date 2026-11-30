# Actors, players and agents

Date: 2026-11-30

Status: slices 1–4 written (unbuilt here; awaiting a build and a headset
test). See Progress.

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

## Progress

- **Slice 1** (`86f7d28c`): `ActorComponent` (`src/engine/ecs/component/actor.rs`)
  created by `Player`, `Agent` and `Actor`; bindings in
  `src/scripting/registries/actor_registry.rs` and
  `actor_runtime_config.rs`. `ActorChanged { actor }` is a signal scoped
  to the actor; adding or removing any actor pushes the unscoped
  `ActorsChanged`, so listeners don't wake for unrelated `DataEvent`s.
- **Slice 2**: interceptor's slots are actors. The host creates
  `Agent.script()` "CPU n" (order 10 + n) before spawning the body, so the
  body uses the actor's avatar; an `ActorChanged` with a new avatar respawns
  the body. `shared_npc`'s pose carries the avatar (the client rebuilds the
  puppet) and its peer report carries the client's avatar requests
  (`set_avatar`, `choose_avatar`).
- **Slice 3**: `avatar_picker_panel({ show_actors = true })`: a "choosing
  for" chip row (the local player selected first; other people are left
  out, they choose their own), cards set the selected actor's avatar, and
  each card stacks chips for the actors using it. It refreshes on
  `ActorChanged` and `ActorsChanged` and stops when the panel is gone.
- **Slice 4**: interceptor creates `Player.local()` ("Player", the network
  name while a peer is present) and a `represents("player")` replica for the
  peer, updated from the pose's avatar. On a client each host CPU is a
  `represents("agent")` replica that appears and goes with the host's NPC
  (`shared_npc` `on_present`, `on_avatar`). `Actor.remember(key)` restores and
  saves an actor's avatar in `actor-avatars.json` (user config directory);
  the host's CPUs use it except in benchmark mode. The local player's avatar
  is not remembered, so benchmarks and profiles start as before. Tests never
  touch the file.

### Not done

- The other scenes (Sakura Twilight Simpler) don't create actors yet.
- An avatar change respawns a CPU at a new spawn point; a live swap
  (`select_avatar`) would keep its place.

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
  peer sees the same avatars. Tests: `actor_tests.rs` (kinds, methods,
  events, MMS round trip, panel clicks and chip stacks),
  `actor_avatars.rs` (store), and the interceptor secondary-motion test
  (CPU agents with bodies).
- Slice 5: interceptor CPU profile and a two-machine session.

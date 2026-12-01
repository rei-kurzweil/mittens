# Mittens 0.12.0 release notes

This release pairs `mittens-engine 0.12.0` with `meow-meow-script 0.12.0` and
`mittens-query 0.6.1`. The private Android host keeps its own `0.1.0` package
version. The desktop window title displays `mittens 0.12.0`.

These highlights cover changes since the 0.11.0 release.

## Breaking: one MMS evaluator, with new closure and array semantics

The legacy engine-side MMS evaluator (`world_evaluator`, `MeowMeowRunner`,
`LoadedMmsModule` and their module helpers) is removed. Every scene, example,
editor panel and asset module runs on the `meow-meow-script` runtime.

- Rust launchers load scenes with
  `universe.load_mms_source_at_path(source, "examples/x.mms")`, the same path
  as `cargo run -- load`. Module exports are listed, materialized or spawned
  through `scripting::module_calls`.
- The MMS-language REPL is removed for now; it will be rebuilt on the new
  runtime.
- Engine code receives scripts' values as plain data
  (`scripting::object::Value`); component trees are the crate's
  `MaterializedCE` throughout.

Script semantics that changed:

- **Closures capture variables by reference.** A closure sees a variable's
  current value and its writes persist; before, it saw the value from when it
  was created and its writes were lost after the call.
- **No caller fallback.** A function no longer sees the variables of the code
  that called it, only its own and those it captured where it was defined.
- **Hoisting.** A block's `fn` declarations exist from the start of the block,
  so helpers can call ones declared later and be mutually recursive.
- **Arrays are shared, like tables.** `let b = a` refers to the same array,
  closures and table fields share it, and `xs[i] = v` writes through it. `==`
  still compares arrays by contents.
- `from`, `as` and `ast` are keywords only inside imports.
- Prefer bare component expressions (`XRHand()`, `PoseCaptureLibrary { }`)
  over `.new()`.
- `ZoneSwept` is renamed `ZoneContact`.

An audit of every bundled script found no code that relied on the old
behaviour apart from one lost write (fixed).

## Avatars and body solving

- Full-body solver with vertical and horizontal postures: standing,
  crouching, hands-and-knees ("cat/dog" mode) with a crawling gait, sitting
  and lying down. `PostureChanged` events report posture changes and knee
  clearance.
- `AVC.collision_detail` adds torso spheres; crawling collides as a low,
  narrow sphere; avatars collide by their legs through overlay collision
  contexts.
- Third-person avatar camera that orbits on the right stick and stops short
  of walls.
- Tiny players: heights down to 2.5 cm scale the whole rig, capsule, hitbox
  and shield, and sync to peers.
- Actors: `Actor`, `Player` and `Agent` components, with `ActorChanged` and
  `ActorsChanged` signals, an avatar picker panel and CPU avatars.
- GLTF height rules (`default_height_if_short`,
  `default_height_if_outside`), with rest height measured from skinned
  geometry.
- Canine and feline tail wags, spring-bone swing limits, and
  `SecondaryMotion.set_paused`.

## Multiplayer and networking

- Shared grabbables and mounts replicate by events, including handoffs and
  late joiners.
- Pausable and resumable UDP channel bindings; hand articulation over UDP
  channels.
- Weapons, damage, health and shields replicate: multiplayer combat rules,
  respawns, shared shield pickups and shared rocket impacts.
- NPC replication: one host runs shared Mittens and peers see replicas.
- The avatar choice is sent on join and on switch (not polled), failed remote
  avatar loads retry, and a solo session builds no remote avatar until a
  peer joins.
- Local voice-driven mouth and finger tracking for the local player.

## Navigation, physics and destruction

- `PathGraph` and `PathFindingSystem` replace hand-written MMS A*.
- Raycastable zones: zones are BVH entries and replace invisible proxy cubes.
- `Physics.raycast` for scripts, tested against imported and cut meshes;
  `RayMissed`; laser beams stop where they hit.
- Integrity and queued damage impacts; blasts push debris and vehicles;
  destroyable buildings, ranges and rooms (the Sakura pool interior breaks
  away, keeping its deck and water).
- Collision contexts and vehicle carry: riders on moving decks (truck beds,
  mech decks) follow them without re-parenting, pitch and roll with the deck,
  and step off level. `Mountable.carry()`.
- Pickup trucks and a drivable mech: hinged doors, seats, a cargo bed, engine
  damage states, rockets and lasers.

## Rendering

- Back-face culling for opaque desktop pipelines (roughly 20–30% faster).
- `MaterialBase.billboard()` and `axial_billboard()`.
- SDF system font for XR UI.
- Baked ambient occlusion for `CombineMesh` outputs, cartoon grass, and the
  mountain sunrise, bliss hills and night lighting scenery.
- Android: compute skinning and morph deformation, ASTC textures, a STAGE
  tracking space, native HTC eye tracking, and a launcher home scene
  (`App.launch` / `App.home`).

## Performance

- Transform changes: lights and skinning find affected components through
  ancestor indexes, writes are batched, and propagation walks a compact
  transform tree (BVH refits per frame dropped from 15.9k to 1.3k nodes in
  the interceptor profile).
- World queries stop at the first match; ComponentRef lookups and mirror
  surfaces are no longer resolved by scanning every frame; bone uploads use
  one staging copy per frame.
- MMS: calls and closure creation no longer copy the visible scope (with
  1,024 names in scope, 47× faster calls and 236× faster closure creation),
  and the script heap frees tables and arrays (before, every table a script
  created lived until the session ended).

## Input and UI

- XR stick turn mode, input settings and a panel dock; `XrGamepadLocomotion`
  for walking and flying; script-controlled XR flight (off by default).
- `InputXR.lock_head`, `AvatarControl.set_paused`.
- Scene-wide mouse events: `MouseWheel`, `MouseLook`, `MouseButtonDown/Up`.

## Meow Meow Script

- Arrays: `push`, index assignment, sharing; `Math.tau`, `assert(cond, msg)`,
  `print` in callbacks.
- Arithmetic on unit values (`-2wu`, `x / 2.0`, same-unit `+`/`-`); `wu`
  values pass where a host expects a number.
- Parse errors give a line and column; statements carry source spans.
- Props-only components (`Data`) accept undeclared fields.

## Examples

New or rebuilt: `interceptor`, `target-practice`, `sakura-twilight`,
`sakura-twilight-simpler`, `twilight_rooftop`, `truck-bed-demo`,
`midnight-alleyway`, `path-finding-benchmark` and a body solver flowchart.

## Upgrading

Use `mittens-engine = "0.12.0"` and, for standalone script hosts,
`meow-meow-script = "0.12.0"`. Cargo treats 0.12 as a new compatibility
boundary from 0.11. Rust code that used `MeowMeowRunner` loads scenes through
`Universe::load_mms_source_at_path` or calls modules through
`scripting::module_calls`. Scripts that relied on a function seeing its
caller's variables, or on arrays being copied, need updating (none of the
bundled ones did).

## Release validation

The workspace builds in release mode. `cargo test --release --lib` shows no
new failures against the pre-release baseline (the remaining failures predate
this release); every `meow-meow-script` test passes. Headset smoke tests of
the closure and array changes are not recorded for this release.

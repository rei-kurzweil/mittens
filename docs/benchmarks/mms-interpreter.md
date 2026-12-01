# MMS interpreter: closure and scene cost

Baseline for the evaluator prerequisites in
[`mms-bytecode-vm.md`](../task/mms-bytecode-vm.md): closures capturing by
reference, heap arrays and slot resolution. The same benchmarks run before and
after each change.

## Micro-benchmark: closures vs scope size

`crates/meow-meow-script/tests/closure_call_bench.rs`, hostless. Each cell is
microseconds per loop iteration over 20,000 iterations. Rows set what is
visible when the closure is defined: N number globals, N 64-element arrays or N
top-level functions. Columns:

| Case | Body |
|---|---|
| empty loop | `acc.total = acc.total + i` (loop and table overhead) |
| named fn call | `acc.total = add(acc.total, i)` |
| table fn call | `api.add(i)` |
| closure create | `let f = fn(x) { return x + i }` |

The evaluator currently snapshots every visible binding into each new closure
(`Evaluator::snapshot`) and clones that snapshot on every call. Call and create
columns should grow with the row's scope size, and arrays should cost more than
numbers because they deep-clone. With capture by reference both should be flat.

```sh
cargo test --release -p meow-meow-script --test closure_call_bench -- --ignored --nocapture
```

## Scene benchmark

`src/scripting/mms_scene_bench.rs`, headless (no GPU, external XR frame,
microphone disabled). Default scenes are the three with the most transitively
imported closures and handlers:

| Scene | `fn(` | `on(` | FrameTick | Modules |
|---|---|---|---|---|
| `examples/sakura-twilight-simpler.mms` | 272 | 165 | 15 | 126 |
| `examples/truck-bed-demo.mms` | 255 | 149 | 14 | 102 |
| `examples/interceptor.mms` | 200 | 128 | 11 | 81 |

Per scene it reports wall-clock load time, then after 120 warm-up frames, per
frame over 600 frames:

- `update_ms`: the whole `Universe::update`;
- `callback_invoke`: queued MMS signal callbacks, split into host request time
  and the rest (interpreter time);
- the hottest callbacks by time, labelled with their signal and scope.

Deferred phase callbacks (keyframes, audio and visual phases) go through
`invoke_deferred_callback` and are not in `callback_invoke`; they are in
`update_ms`. No one is playing, so this measures idle scene logic: NPCs,
patrols, smoke, FrameTick handlers. Weapon firing and vehicle driving need
scripted input and are not covered yet.

```sh
cargo test --release --lib mms_scene_bench -- --ignored --nocapture
# options
MMS_BENCH_SCENES=examples/interceptor.mms MMS_BENCH_FRAMES=1200 \
MMS_BENCH_OUTPUT=docs/benchmarks/data/mms-scene-before.json \
  cargo test --release --lib mms_scene_bench -- --ignored --nocapture
```

## Results

### Baseline, tree walker with copied closure environments (2026-11-30, acer-10400, release)

Closure micro-benchmark, µs per iteration over 20,000 iterations:

| Scope at definition | empty loop | named fn call | table fn call | closure create |
|---|---|---|---|---|
| 0 numbers | 0.572 | 1.054 | 1.069 | 0.663 |
| 16 numbers | 0.519 | 1.666 | 1.701 | 2.931 |
| 128 numbers | 0.529 | 8.553 | 8.575 | 20.617 |
| 1024 numbers | 0.515 | 65.602 | 65.322 | 166.030 |
| 4 arrays x 64 | 0.529 | 4.825 | 5.314 | 4.712 |
| 32 arrays x 64 | 0.527 | 33.040 | 36.938 | 35.764 |
| 16 functions | 0.516 | 3.620 | 3.619 | 4.484 |
| 128 functions | 0.531 | 25.162 | 25.643 | 38.003 |

Calls and closure creation grow linearly with the bindings visible at the
definition; arrays cost more per binding (deep clones). The loop itself is
flat.

Scene benchmark, idle (600 frames after 120 warm-up frames):

| Scene | load_ms | update_ms/frame | callback_invoke/frame | callbacks/frame |
|---|---|---|---|---|
| `examples/truck-bed-demo.mms` | 147.9 | 1.973 | 0.048 | 1.0 |
| `examples/interceptor.mms` | 282.1 | 1.352 | 0.049 | 2.0 |
| `examples/sakura-twilight-simpler.mms` | 324.0 | 2.015 | 0.184 | 2.0 |

Idle scenes run little script; the NPC workload is the comparison that
matters. Interceptor CPU profile with 2 NPCs and a loopback peer
(`CONNECT=1`, `tests/compare-interceptor-pumps.sh`, after the shared link
FrameTick): `callback_invoke` 3.02 ms per frame (interpreter 2.88 ms),
10.8 callbacks per frame.

Scene benchmark, interceptor with 2 NPCs (`MMS_BENCH_INTERCEPTOR_NPCS=2`, no
peer, no play fixture), the NPC workload the VM is compared on:

| load_ms | update_ms/frame | callback_invoke/frame | interpreter/frame | worst frame invoke | callbacks/frame |
|---|---|---|---|---|---|
| 321.8 | 4.429 | 1.580 | 1.512 | 6.189 | 7.2 |

The 7 FrameTick callbacks per frame take 1.505 ms (about 215 µs each).

Seen while running it (not a benchmark issue): Sakura's secondary motion
chains for `shared_gohei_joint_1` and `shared_gohei_second_shide_joint_1`
match no transforms in the armature, so those chains don't run.

### Closures by reference (2026-12-01, acer-10400, release, 611cb7f7)

Meowbyte step 3: closures capture shared bindings of the names they use;
calls run in the closure's environment.

| Scope at definition | empty loop | named fn call | table fn call | closure create |
|---|---|---|---|---|
| 0 numbers | 0.701 | 1.419 | 1.319 | 0.707 |
| 16 numbers | 0.646 | 1.386 | 1.287 | 0.701 |
| 128 numbers | 0.637 | 1.371 | 1.279 | 0.710 |
| 1024 numbers | 0.649 | 1.387 | 1.298 | 0.702 |
| 4 arrays x 64 | 0.650 | 1.377 | 1.277 | 0.711 |
| 32 arrays x 64 | 0.634 | 1.369 | 1.265 | 0.712 |
| 16 functions | 0.639 | 1.385 | 1.330 | 0.769 |
| 128 functions | 0.642 | 1.360 | 1.272 | 0.704 |

Call and creation cost no longer depend on what is in scope: with 1,024
names, a call is 47× cheaper (65.6 → 1.39 µs) and creating a closure 236×
(166 → 0.70 µs). With nothing in scope a call is about 0.35 µs slower and
the empty loop about 0.13 µs slower than before: each variable access now
goes through a shared, locked cell. The resolver and VM (steps 5–6) replace
both with register and upvalue indexing.

### Interceptor with 2 NPCs after steps 3–6 (2026-12-01, acer-10400, release, fa5edd48)

`mms_scene_bench`, `MMS_BENCH_INTERCEPTOR_NPCS=2`, no peer:

| Evaluator | callback_invoke/frame | interpreter/frame | FrameTick (7 calls) | per call |
|---|---|---|---|---|
| Tree walker, baseline (2026-11-30) | 1.580 | 1.512 | 1.505 | ~215 µs |
| Tree walker, closures by reference + heap arrays | 0.221 | 0.168 | 0.217 | ~31 µs |
| VM, first version (`MMS_VM=1`) | 2.463 | 2.374 | 2.360 | ~337 µs |
| VM, collection paced by heap growth (3d6ee78b) | 0.195 | 0.133 | — | — |
| VM, incremental collection (32fe6ba9) | 0.183 | 0.125 | — | — |
| VM, collection off (`MMS_VM_GC=0`, diagnostic) | 0.183 | 0.123 | — | — |
| VM, collection steps capped at 50 µs (cc941512) | — | 0.132 | — | — |

The tree walker's NPC script time fell about 9× from steps 3 and 4. The
first VM run is 14× slower than it: it ran a full mark-and-sweep of the
heap after every callback (7 per frame over every table, closure and
template the scene holds). Collection is now paced by allocation since the
last one: the VM is then 21% faster than the tree walker (0.133 against
0.168 ms/frame), about 11× the original baseline. Its worst frame is 2.04
ms against the tree walker's 0.45: a full collection lands in one
callback. Next: incremental (or generational) collection, and fewer
allocations per callback. The VM run also delivered more `DataEvent`
callbacks per frame (0.12 against 0.02), to check.

Worst frame invoke (interceptor, 2 NPCs): tree walker 0.453 ms; VM with
paced full collections 2.039, incremental 1.661, steps capped at 50 µs
0.619, collection off 0.328. Uncapped incremental steps each swept about
0.25 ms, and 7 callbacks a frame each ran one.

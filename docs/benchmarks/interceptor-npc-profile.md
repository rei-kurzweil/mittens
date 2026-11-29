# Interceptor NPC performance comparison

Compare zero and two NPC Mitten with the same build, camera, resolution,
graphics settings and warm-up. Both NPCs run the actual interceptor AI; their
random initial positions and subsequent patrol or combat may vary. Capture
several runs and record whether they are visible, walking, firing or idle.
The two-NPC case starts them automatically after one second for profiling;
the ordinary scene still starts with none.

## Headless CPU and MMS

```sh
cargo test --release --lib mms_scene_bench --no-run
MMS_BENCH_SCENES=examples/interceptor.mms MMS_BENCH_PREPARE_RENDER=1 \
  MMS_BENCH_WARMUP=240 MMS_BENCH_FRAMES=600 CAT_PROFILE_SYSTEMS=1 \
  MMS_BENCH_OUTPUT=/tmp/interceptor-cpu-0.json \
  cargo test --release --lib mms_scene_bench -- --ignored --nocapture
MMS_BENCH_SCENES=examples/interceptor.mms MMS_BENCH_PREPARE_RENDER=1 \
  MMS_BENCH_INTERCEPTOR_NPCS=2 MMS_BENCH_WARMUP=240 MMS_BENCH_FRAMES=600 \
  CAT_PROFILE_SYSTEMS=1 MMS_BENCH_OUTPUT=/tmp/interceptor-cpu-2.json \
  cargo test --release --lib mms_scene_bench -- --ignored --nocapture
```

The two-NPC run asserts that at least three Mitten models are present. Update
time and CPU render preparation are separate; the uploader does not use a GPU.
`MMS_BENCH_INTERCEPTOR_NPCS` takes any count up to 12. Set
`MMS_BENCH_INTERCEPTOR_SECONDARY_MOTION=off` on an NPC run to pause
both NPCs' secondary motion (as the demo's "Secondary" pedestal does) and
compare with the default, where it runs. The report records the average
number of paused secondary-motion roots, which should be non-zero only in the
`off` run.
Callback timings exclude deferred visual-phase callbacks, so they cannot be
subtracted from all script work. The headless scene has synthetic XR input,
no headset pacing and no GPU time; it cannot predict headset FPS.

## Stereo GPU timestamps

On a machine with Vulkan hardware, use the same GPU, extent and scene state:

`tests/profile-interceptor-gpu.sh` runs all three cases: zero NPCs, two with
secondary motion running, and two with it paused. Its per-frame JSON includes
`paused_motion_roots`; check it before attributing a timing difference to
pausing.

```sh
SHIP_PROFILE_SOURCE=examples/interceptor.mms SHIP_PROFILE_ROOM=interceptor \
  SHIP_PROFILE_CASE=full SHIP_PROFILE_GPU_PASSES=1 SHIP_PROFILE_UPDATE_TIMINGS=1 \
  SHIP_PROFILE_WARMUP=240 SHIP_PROFILE_FRAMES=480 \
  SHIP_PROFILE_OUTPUT=/tmp/interceptor-gpu-0.json \
  cargo test --release --lib profile_ship_stereo -- --ignored --nocapture
SHIP_PROFILE_SOURCE=examples/interceptor.mms SHIP_PROFILE_ROOM=interceptor \
  SHIP_PROFILE_CASE=full SHIP_PROFILE_GPU_PASSES=1 SHIP_PROFILE_UPDATE_TIMINGS=1 \
  SHIP_PROFILE_INTERCEPTOR_NPCS=2 SHIP_PROFILE_WARMUP=240 SHIP_PROFILE_FRAMES=480 \
  SHIP_PROFILE_OUTPUT=/tmp/interceptor-gpu-2.json \
  cargo test --release --lib profile_ship_stereo -- --ignored --nocapture
```

Add `SHIP_PROFILE_INTERCEPTOR_SECONDARY_MOTION=off` to the two-NPC command for
the paused comparison. Spawn positions and behavior can vary between runs.

Set `SHIP_PROFILE_WIDTH` and `SHIP_PROFILE_HEIGHT` to the headset's per-eye
extent. This is an offscreen stereo capture, not an OpenXR compositor run;
compare its GPU pass timestamps and deformation counters rather than FPS.

## MSAA, bloom and NPC matrix

`tests/profile-interceptor-matrix.sh` runs 18 one-minute offscreen stereo
captures at 1920x1920 per eye: 0, 1 and 2 NPCs x MSAA off, 2x and 4x x bloom
off and on. Each run puts the spawn-side launcher in the right hand with a
scripted `GrabStart` at its handle (no ray), then walks, looks around, sways
the hand and fires one rocket every 10 s
(`SHIP_PROFILE_MOTION=interceptor_play`). Half a second before each shot a
bench hook in the scene source calls `range_gear.launcher.load()`, which
chambers a round without a reload; an ordinary restock would wait until the
launcher is let go. The report's `rockets` gives fired versus scheduled
launches in the sampled frames. A warning also marks runs with fewer NPCs
present at the end than requested.

Every interceptor profile and the headless bench call
`range_gear.set_benchmark_mode(true)`: NPCs still aim and fire at the player,
but hits and rocket splash do no damage, so the player is never downed (a
downed player lies still for 30 s and cannot fire), and the Add, Remove and
Secondary pedestals ignore clicks, so the swept right laser cannot change
the scene while firing.

Until 2026-11-28 every "2 NPC" run had one NPC: a parser bug left `for`
variables unbound, so `text.set_text(...)` in the pedestal label refresh
failed at the end of the first spawn and aborted `spawn_npcs(2)`
([analyzer ticket](../task/mms-static-analyzer.md)). The profiler logs
`INTERCEPTOR_NPCS` after the spawn, at sampling start and at the end.
`SHIP_PROFILE_MSAA`, `SHIP_PROFILE_BLOOM` and `SHIP_PROFILE_INTERCEPTOR_NPCS`
(any count up to 12) select a single run. The table lands in
`/tmp/interceptor-matrix/results.md` and `results.csv`; a "Launcher held"
value below 100% means the grab did not hold.

The capture waits for the GPU after every frame, so "CPU work" in the table is
update + prepare + record/submit, with the GPU wait in its own column. The
first run below reported the frame total, which included that wait.

### First matrix run (2026-11-28, GTX 1080, 1920x1920 per eye)

[Raw results](data/interceptor-matrix-2026-11-28-gtx1080.csv). The
launcher grab missed (held 0–5%), so no rockets were fired
([fix](../task/sta-launcher-handle-first-grab.md)). The 1- and 2-NPC rows
match closely; later runs report `npcs_present` to confirm both spawned.

- 0 NPCs: GPU 3.7–5.2 ms, frame total 12.6–14.5 ms, update ~4.9 ms.
- 1–2 NPCs: GPU 5.7–9.1 ms, frame total 22.4–27.5 ms, update ~11.4 ms. NPC
  logic adds ~6.5 ms of update per frame; that, not rendering, is the limit.
- The frame total includes the GPU wait. Subtracting roughly the GPU time,
  CPU work is ~9 ms at 0 NPCs and ~16 ms at 2: CPU-bound either way.
- MSAA off/2x/4x differences are within run-to-run noise.
- Bloom adds ~1.5–2.6 ms GPU and ~2.5 ms CPU with NPCs.

## CPU drill-down

`tests/profile-interceptor-cpu.sh` captures 0 and 2 NPCs (MSAA 4x, bloom off,
`interceptor_play`, one minute each) and writes `/tmp/interceptor-cpu/cpu.md`:
the frame budget without GPU wait; update time by universe phase and system
stage; callback service split into lease, host requests and interpreter;
per-callback-label calls and ms; host and velocity-step counts; render record
stages and counts; world queries (`World::run_query`, any caller) and
`query_revision` changes per frame; and which stages grow in the slowest 5%
of frames.
`OUT=/tmp/interceptor-matrix REUSE=1` summarizes an existing matrix run
instead. `PERF=1` also samples each run with `perf` (line tables in the
release build) and writes the top self-time symbols to `<run>.perf.txt`;
that profile includes load and warm-up.

### First valid 0 vs 2 NPC run (2026-11-28, GTX 1080, 1920x1920, MSAA 4x)

[Report](data/interceptor-cpu-2026-11-28-gtx1080.md). Both NPCs present
throughout, launcher held, 6 of 6 rockets in both runs, player unharmed.
Earlier "2 NPC" figures (the matrix above included) are one NPC.

| ms per frame | 0 NPCs | 2 NPCs |
|---|---|---|
| CPU work (update + prepare + record) | 10.4 | 23.5 |
| GPU graphics | 4.3 | 8.7 |
| Estimated fps, 1000 / max | ~96 (CPU) | ~43 (CPU) |

About 6.6 ms of CPU per NPC. The +13.1 ms:

- secondary motion +4.1 (1.27 → 5.37), about 2 ms per NPC;
- scripts +2.3, nearly all interpreter: `FrameTick` 7.1 calls/frame at
  ~290 µs; host requests ~0.13 ms. Callbacks run inline on the update
  thread, so this is on the critical path;
- avatar IK +1.4;
- final command processing +1.25, all in the first command flush (the
  signal drain and second flush are ~0);
- render record +1.3 (≈214 more draws), prepare +0.2;
- contacts and velocity (`contact_before_velocity`, `velocity_*`,
  `xr_input_and_contact`) +1.2; `contact_before_velocity` and callbacks
  drive the slowest 5% of frames;
- the rest about +1.3.

One frame reached 69.6 ms (record 43.6 ms, `material_sync` 37 ms): a
one-off upload, not a steady cost.

### After the query fixes (2026-11-29, same machine and settings)

[Report](data/interceptor-cpu-2026-11-29-gtx1080-query-fixes.md). Commit
`9565f683`: `find_component` stops at the first match,
`component_matches_selector` checks only the component, children are
visited without allocating, and the avatar's model GLTF lookup is cached
([ticket](../task/component-ref-per-frame-resolution.md)). 6 of 6 rockets,
both NPCs present.

| ms per frame | 0 NPCs before → after | 2 NPCs before → after |
|---|---|---|
| CPU work | 10.4 → 9.2 | 23.5 → 17.8 |
| update | | 11.1 (after) |
| secondary motion | 1.27 → 0.22 | 5.37 → 0.69 |
| Estimated fps, 1000 / max | ~96 → ~109 | ~43 → ~56 |

CPU per NPC fell from about 6.6 ms to 4.3 ms. `evaluator::collect`,
`matches_compound` and `matches_attribute` (about 14% of self time before)
are gone from the perf top 60. Secondary motion was the biggest winner:
its per-chain joint-root and selector checks went through the same walks.

Still per frame with 2 NPCs:

- 5,806 world queries (1,926 at 0 NPCs). Each is now cheap, but they remain
  the target of the `BoundRef` work.
- `query_revision` changes 9.8 times per frame on average but in only 11% of
  frames (4% at 0 NPCs): changes come in bursts (spawns), so caching on the
  global revision holds for most frames.
- Remaining NPC cost: systems +3.7 (avatar IK +1.3), scripts +2.3 (the
  `FrameTick` interpreter, ~300 µs per call), first command flush +1.2,
  render record +1.3.
- Perf top: transform change fan-out about 11.5% (`propagate_subtree` 5.9,
  `LightSystem::transform_changed` 2.4,
  `SkinnedMeshSystem::transform_subtree_changed` 2.3,
  `BvhSystem::queue_transform_subtree` 0.9), vulkano command-buffer tracking
  about 7%, SipHash about 4.7%, unnamed libc 8.2%.

### Transform fan-out step 1 (2026-11-29, same settings)

[Bug](../bugs/transform-change-fan-out.md). Lights and skinning find what a
transform change affects through an ancestor index instead of walking the
subtree. 2 NPCs: CPU work 17.8 → 16.7 ms, update 11.1 → 9.9 ms, est. ~60 fps;
0 NPCs: 9.2 → 8.5 ms. Per frame with 2 NPCs: 120 transform changes,
18.6k nodes visited by `propagate_subtree`, 16.1k by the BVH refit queue.

## Vantages

`tests/profile-interceptor-vantages.sh` holds the XR camera at 6 views for
2 s each (1.5 s sampled) while the scene runs: from the players' spawn
looking forward (north, into the hangar), forward and up 45°, left 25° and up
45°, right 25° and up 45°; and forward from the south-west and south-east
corners inside the spawn's opening. Defaults are 0 and 2 NPCs at MSAA 2x and
4x with bloom off (`BLOOM_MODES="off on"` adds bloom). `vantages.md` lists
estimated fps (1000 / max(CPU, GPU), headless), GPU mean and p95, CPU, draws
and the limiting side per view.

## Headset capture

```sh
cargo build --release --example profile-sakura-xr
CAT_PROFILE_SYSTEMS=1 target/release/examples/profile-sakura-xr interceptor-0 /tmp/interceptor-xr-0 --warmup 30 --sample 60
CAT_PROFILE_SYSTEMS=1 target/release/examples/profile-sakura-xr interceptor-2 /tmp/interceptor-xr-2 --warmup 30 --sample 60
```

Use the same viewpoint and player movement in both captures. Compare projection
rate, frame time tails, update phases, skinning, render preparation and
deformation counts. GPU completion wait is a CPU wait, not measured GPU time;
the headset report does not yet include per-eye GPU timestamps. Use the
offscreen timestamp capture above or the headset vendor's GPU profiler for
actual GPU timings.

## Initial visibility comparison

On 2026-11-27, a headless release capture with 240 warm-up and 600 sampled
frames averaged 12.416 ms/update with full motion and 12.461 ms with visibility
control. The visibility run averaged 1.60 paused motion roots; secondary
motion averaged 5.600 ms versus 5.541 ms, while callback time rose from 1.751
to 1.888 ms. CPU render preparation was 0.262 versus 0.264 ms. This single
capture does not demonstrate a speedup: NPC behavior and the amount of
occlusion can change during sampling. Inspect collision-frame construction,
constraint work and which chains were paused, and repeat in a controlled
occlusion scene before deciding whether the policy is worthwhile.

The interceptor demo no longer runs this check: it showed no speedup and added
callback time. Its NPCs' secondary motion is now switched from a pedestal
instead. `secondary_motion_visibility` remains available to other scenes
through the `secondary_motion_observer` option.

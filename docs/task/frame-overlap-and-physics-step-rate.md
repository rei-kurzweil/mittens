# Frame overlap (CPU/GPU) and the physics step rate

Status: investigating. Measurement added (`gpu_done_ms`, `end_frame_ms`,
`MITTENS_PHYSICS_HZ`); no behaviour change yet.

Related: [OpenXR render submission pipelining](openxr-render-submission-pipelining.md)
(Phases 1-4 done: one completion wait per XR frame).

## What the radio-morning recordings show (2026-12-15, GTX 1080, Focus 3)

Medians per frame, ms (`benchmarks/perf-2026-12-15_16-*.mms`):

| situation | fps | update | record | xr - record - wait | gpu |
|---|---|---|---|---|---|
| spawn | 41.5 | 7.1 | 4.0 | 10.9 | 4.6 |
| security room | 56 | 7.4 | 2.9 | 5.5 | 2.0 |
| 15 s after 3 raiders | 40 | 13.3 | 2.7 | 7.4 | 2.1 |
| battle | 17.6 | 39.0 | 3.9 | 9.8 | 3.1 |
| after battle, truck exploded | 27.7 | 16.6 | 5.3 | 12.3 | 4.1 |

- The GPU reports 2-5 ms per frame: not fill-bound on desktop.
- Inside the XR render, 5-12 ms is neither recording nor the runtime's
  frame wait. The candidates are the completion fence wait
  (`submit_xr_completion_and_wait`: the CPU idles until the GPU finishes
  both eyes) and `xrEndFrame`. Now timed as `gpu_done_ms` and
  `end_frame_ms`.
- `wait_ms` (xrWaitFrame) is ~0: the runtime never has to hold us back.

## 1. CPU and GPU take turns

Each XR frame today: update -> prepare -> record and submit eyes -> CPU
waits for the GPU (completion fence) -> release image -> xrEndFrame. The
next update starts only after that, so a frame costs about
cpu + gpu (+ the runtime's latency), not max(cpu, gpu).

Read the next recording before choosing:

- `gpu_done_ms` close to `gpu_ms`: plain serialisation. Overlap would save
  about gpu_ms per frame (2-5 ms).
- `gpu_done_ms` well above `gpu_ms` (e.g. 10 vs 4.5 at the spawn): the GPU
  is busy with work our timestamps don't cover (the runtime's compositor
  and the streaming encoder share the GPU; mirror/probe captures, compute
  deformation), or submission latency. Find that first; overlap still
  hides it from the CPU.
- `end_frame_ms` large: the runtime blocks in xrEndFrame; nothing to
  overlap on our side, look at runtime settings.

### Overlap options

a. **Release without the CPU wait.** The pipelining ticket keeps one
   completion wait because release carries no fence. Check
   XR_KHR_vulkan_enable(2)'s rules: work submitted to the binding's queue
   before xrReleaseSwapchainImage is ordered before the runtime's use of
   the image (the reference hello_xr waits on its command-buffer fence only
   before reusing it, not before release). If the spec says so, the fence
   wait can move to "before reusing this frame's resources", one frame
   later.
b. **Two frames in flight.** Needed for a either way: CPU-written
   per-frame data (instance/uniform buffers, bone palettes, descriptor
   updates, Vulkano's retained submission chain) gets two slots; attachments
   on one queue can stay single. Then the next frame's update runs while
   the GPU draws.
c. **Update during the wait.** Without (a): start the next update (not
   rendering) on the main thread before the wait. That needs the frame's
   render inputs snapshotted (they are, in the VisualWorld) and the XR
   pose prediction moved: today the update consumes a located pose.

Validate on the headset: validation layers, 2,000 frames, session
restart, and fps/tail frame time against the same recording spots.

## 2. The 120 Hz physics step

`VelocitySystem::take_steps`: fixed 1/120 s steps, at most 4 a frame
(below 30 fps physics runs slower than real time). Each step runs velocity
integration, a full command-queue flush, deck carries, capsule preparation
and static contact (`system_world_update.rs`).

Implications:

- Steps per frame = 120 / fps: 1.33 at 90 fps, 2.8 at 42 fps, capped at 4.
  Every slowdown elsewhere makes physics cost more (bounded by the cap).
- Below 30 fps (battles: 15-18) physics, and everything moved by it, runs
  in slow motion: at 15 fps, half speed.
- 120 Hz does not divide 90 Hz: frames alternate 1 and 2 steps, and there
  is no interpolation, so moving bodies (the player's own locomotion root
  included) advance unevenly frame to frame: judder.
- The cost per step is mostly fixed: at the spawn only 2 bodies move and
  contacts still take ~0.45 ms a step, so the per-body check against the
  static world (or the per-step flush) dominates, not the body count.

Experiments (`MITTENS_PHYSICS_HZ`, `MITTENS_PHYSICS_MAX_STEPS`):

- 90 Hz: one step a frame at the headset's rate, 25% fewer steps; watch
  springs, grounding, raider movement, rockets and fast projectiles.
- 60 Hz: halves the steps; checks what tunnels or goes soft.
- Compare `physics_steps`, `velocity_contacts`, `velocity_command_flush`,
  `static_contact` and fps at the same spots.

Results: at 90 Hz (2026-12-15) no visible breakage over ~20 minutes in
radio-morning; stutter only in the first tens of seconds at the spawn,
while the frame rate was still settling.

Physics steps are now counted from the XR display time step
(`OpenXRSystem::display_dt_sec`: the difference of predicted display
times, whole display periods) instead of the wall clock, so a steady 45
fps at 90 Hz physics runs exactly 2 steps every frame; without a session,
the wall clock.

Directions after measuring: run at the display rate (or a divisor) with
render interpolation for the rest; skip per-step work for bodies at rest;
make the per-step flush and contact check cheaper (a probe that counts
candidate colliders per body per step).

# Frame overlap (CPU/GPU) and the physics step rate

Status: overlap step 1 written 2026-12-27 ([plan](#overlap-plan-2026-12-27)),
on by default since 2026-12-28 ([results](#step-1-results-2026-12-28));
`MITTENS_FRAME_OVERLAP=0` turns it off. Session and damage checks, and the
display lead below, are still to do. Measurement is in (`gpu_done_ms`, `end_frame_ms`,
`MITTENS_PHYSICS_HZ`).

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

## Overlap plan (2026-12-27)

Replaces options a-c above. Step 1 is option (a) with the wait moved only as
far as the next frame's render, which needs none of (b)'s second copies.

### What it's worth

Averages at Union, standing still (`benchmarks/perf-2026-12-27_23-*.mms`,
recorded on `27cac1b3`), ms:

| train | frame | update | prep | record | GPU wait | end of frame | all but end of frame |
|---|---|---|---|---|---|---|---|
| undamaged | 22.5 | 5.6 | 1.3 | 3.6 | 6.0 | 5.5 | 17.0 |
| damaged | 22.9 | 6.2 | 1.2 | 4.3 | 6.0 | 4.6 | 18.4 |

A steady 45 fps allows 22.2. The update (5.6-6.2) is about as long as the GPU
wait (6.0), so running the two together could hide most of the wait: up to
about 5-6 ms a frame, if the runtime doesn't take it back (see Risks). It is
spare time at 45 fps, not 90: update, prep and record alone are 10.5-11.7 of
a 90 fps frame's 11.1.

### What OpenXR allows

- **Releasing with GPU work pending is allowed.** The Vulkan binding has the
  runtime treat a released image as "being referenced by command buffers
  submitted to the VkQueue ... which have not yet completed execution"
  ([XR_KHR_vulkan_enable2, swapchain image layout](https://github.com/KhronosGroup/OpenXR-Docs/blob/main/specification/sources/chapters/extensions/khr/khr_vulkan_enable2.adoc)).
  The work must already be submitted, on the binding's queue, and leave the
  image in COLOR_ATTACHMENT_OPTIMAL. So the statement in the
  [pipelining ticket](openxr-render-submission-pipelining.md) that a
  completion wait is needed before release is stricter than the spec.
- `xrEndFrame`: no requirement found that the GPU has finished.
- `xrWaitFrame` for the next frame may run once this one has begun. We call
  it after `xrEndFrame`, so our order doesn't change.
- The runtime may use the queue in `xrBeginFrame`, `xrEndFrame`,
  `xrAcquireSwapchainImage` and `xrReleaseSwapchainImage`; no other thread of
  ours may submit during those. All our submissions are on the main thread.

### Step 1: wait before the next render, not before release

```text
now:    update  prep  record+submit  WAIT  release  end frame | update ...
step 1: update  WAIT (what's left)  prep  record+submit  release  end frame | update ...
```

The GPU draws frame N while the CPU updates frame N+1. `Universe::update`
never touches the renderer: uploads, mesh edits, texture publication and
descriptor changes all start in `Universe::render` (`prepare_render`). So
with the wait at the top of `render`, nothing the GPU reads can change under
it, and no buffer, attachment or command buffer needs a second copy.

Written 2026-12-27: the pending batch lives in `openxr_frame_overlap.rs`, and
`Universe::finish_frame_in_flight` waits for it at the top of `render` and
before the hosts exit. Session stop needs nothing extra: `xrEndSession` is
called during an update, and the next render or the exit does the wait.

Changes:

1. `xr_renderer.rs`: split `submit_xr_completion_and_wait` into submit and
   wait-and-reset.
2. A small new module beside `openxr_system.rs` (which is oversized: see
   [its boundaries ticket](openxr-system-module-boundaries.md)) holding the
   pending batch: fence submitted or not, and its image index.
3. `render_xr`: with the switch on, submit the fence, release, end the frame,
   and leave the batch pending. `finish_xr_batch_after_external_wait` moves
   to the wait: it retires Vulkano's submission chain and
   `xr_image_in_flight`, so neither may be touched earlier.
4. `Universe::render`: finish the pending batch before `prepare_render`.
   Frames that render nothing (`should_render` false, lost tracking, no XR
   camera) go through the same call.
5. Still wait at once, as today: when a window camera is drawn too (its
   submissions join the same chain, after the fence), on the clear path for a
   format mismatch, and when a batch fails.
6. Session stop, restart and teardown: finish or idle the pending batch
   before the fence, swapchain or views go. Drop already idles the device;
   the stop and restart paths need reading.
7. Switch: `MITTENS_FRAME_OVERLAP` (`0` is off). With it on, `gpu_done_ms`
   reads what is left of the wait, timed in `render`.

Size: about four files. The delicate part is the error and session paths.

### Step 1 results (2026-12-28)

One recording each at Union, same build (`benchmarks/perf-2026-12-28_00-*.mms`):

| | train arrives, off | on | paused, off | on |
|---|---|---|---|---|
| seconds recorded | 19 | 19 | 36 | 32 |
| fps, average | 44.1 | 44.5 | 44.0 | 44.9 |
| fps, worst second | 39.1 | 44.4 | 42.1 | 44.5 |
| seconds under 44.4 fps | 4 | 0 | 17 | 0 |
| seconds with no frame over 30 ms | 0 | 1 | 0 | 25 |
| `gpu_done_ms` | 5.0 | 0.6 | 6.6 | 0.8 |
| `end_frame_ms` | 5.3 | 9.6 | 4.4 | 10.3 |

The wait before the next render is nearly gone and `end_frame_ms` grew by
about as much. With fps held at 45 that is expected whether the time is
spare or the runtime is waiting for the GPU, so the sum can't tell them
apart; the missing dips are the evidence of a gain. Step 2 has at most 0.8 ms
of wait left to win here, so it isn't worth doing for this scene.

Delay: our own order adds none, but the runtime could start frames earlier
now that images arrive earlier. Recordings hold `display_lead_ms` (from
reading a frame's poses to its predicted display time) and `overlapped` (1
when every frame overlapped, 0 when none did): record the same spot with the
switch on and off and compare the lead. It is the runtime's prediction, so a
frame that misses its refresh is later than it says.

### Step 2, only if step 1 leaves a wait: overlap recording too

Two frames in flight, waiting only for the one before last. From the code:

| resource | today | needs |
|---|---|---|
| instance, camera, light buffers (`vulkano_retained_uploads.rs`) | a busy buffer is replaced, never overwritten | safe, but would allocate every frame and throw away the retained scene commands keyed on it: key by frame slot |
| retained command buffers | `SimultaneousUse` | a slot in their key |
| bones, deformed vertices | staged copies into one GPU buffer | order on the queue is enough; check the barriers across frames |
| material snapshots | up to 8 a binding, an error past that | free ones as frames finish |
| MSAA, depth, post targets | one set | one queue: check the barriers across frames |
| mesh edits, damage | copies in queue order | fine |
| new skinned meshes | `device.wait_idle()` | stalls, not wrong; hitch on load |
| fence, `xr_image_in_flight` | one | two |

Much more work for at most what step 1 leaves (`gpu_done_ms`).

### Risks

- **The runtime may wait for the GPU itself** in release, end frame or the
  next `xrWaitFrame`. Then the time moves to `end_frame_ms` or `wait_ms` and
  nothing is gained. Not knowable from the spec; step 1 is the cheap way to
  find out.
- **`end_frame_ms` may not all be spare.** It gets smaller as frames get
  heavier (5.5 to 3.1), so part of it looks like pacing, but it hasn't been
  seen near zero.
- **Delay:** step 1 should add none. Poses are still located in the same
  frame that draws them, and the GPU starts no later. Step 2 could add some.
- A GPU error shows up a frame later, after the image was released.

### Checks

- Fence and chain test on the GPU (`xr_renderer_tests.rs`, ignored by
  default): submit, don't wait, finish later, reuse the image views.
- Headset, switch off then on, same spot at Union, standing still and as the
  train arrives: fps, `worst_frame_ms`, and the sum `gpu_done_ms` +
  `end_frame_ms` + `wait_ms` (a gain only counts if the sum falls or fps
  rises).
- Validation layers once; shooting the train and truck; headset off and on;
  session restart; desktop window alongside XR; quit mid-frame.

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

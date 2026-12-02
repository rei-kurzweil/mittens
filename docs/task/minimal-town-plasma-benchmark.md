# Minimal Town plasma benchmark

Date: 2026-12-02

Status: written, not yet run (no toolchain where it was written). Run it on
the GTX 1080 and record the results here.

## What it measures

`profile_minimal_town_plasma` (`src/engine/graphics/vulkano_town_profile.rs`)
renders `examples/minimal-town-headless.mms` offscreen in stereo at 1920 x
1920 per eye with 4x MSAA and a 100 degree field of view, in play. That scene
builds the same town as the playable `examples/minimal-town.mms` from the
two prefabs in `assets/components/towns/` (`minimal_town_buildings`,
`minimal_town_arena`) and holds the scenario itself; it has no network peer,
dock or panels, and the harness only sets its warmup and segment lengths:

- the local player is Miku, holding a plasma rifle in the right hand;
- three NPC Mittens: one on the base roof with a machine pistol, the
  driver of the Mittens' truck with a plasma rifle, and its gunner with a
  machine pistol (the squad's first three slots);
- after an 8 s warmup (spawning, boarding), four 6 s segments, twice:
  `look` (standing on the main roof facing the Mitten base), `walk` (a
  small circle, the view sweeping), `fire` (1.2 s rifle bursts, 0.6 s
  apart, under the overheat limit), `walk_fire`;
- the NPCs fight throughout; the player takes no damage.

Per frame it records the MMS/ECS update with its phase breakdown
(`update_cpu_profile`, about 40 phases), render preparation, command
recording with its CPU stages, and both eyes' GPU time (deformation and
graphics; per pass with `SHIP_PROFILE_GPU_PASSES=1`). CPU and GPU run
serially in the harness, so a pipelined frame costs about max(cpu, gpu);
`estimated_fps` uses that. The headset compositor, reprojection and OpenXR
frame pacing are not included, so treat the estimate as an upper bound.

## Running it

```sh
SHIP_PROFILE_GPU_PASSES=1 TOWN_PROFILE_OUTPUT=/tmp/town.json \
  cargo test --release --lib profile_minimal_town_plasma -- --ignored --nocapture
```

Overrides: `TOWN_PROFILE_WIDTH`, `TOWN_PROFILE_HEIGHT` (1920),
`TOWN_PROFILE_MSAA` (`4x`, `2x`, `off`), `TOWN_PROFILE_FOV` (100),
`TOWN_PROFILE_WARMUP_SECONDS` (8), `TOWN_PROFILE_SEGMENT_SECONDS` (6),
`TOWN_PROFILE_CYCLES` (2). Per-pass GPU timestamps add boundaries that can
perturb overlap; compare `gpu_ms` with and without them.

The result (`TOWN_PROFILE_RESULT` on stdout, and the JSON file with a
`.frames.json` beside it) has `overall` and per-`segments` summaries. Each
gives mean/median/p95 timings, `estimated_fps`, `bound_by` (cpu or gpu),
and `where_time_goes`: update phases, GPU passes and recording stages,
largest first. `census` samples the NPC model count and live plasma bolts
once a second; a warning prints if fewer than three Mittens appear or no
bolt was ever seen.

## Budgets

45 fps is 22.2 ms per frame; 75 fps is 13.3 ms. Both CPU (update +
prepare + record) and GPU must fit. Earlier numbers for scale: a flat
full-screen pass at 1920 x 1920 x 2 with 4x MSAA costs about 0.45 ms on the
1080 (gpu-benchmark-runbook.md), so most GPU time will be scene content.

## What to look at for 75 fps

Candidates to check against the numbers, not conclusions:

- Avatars: four skinned humanoids (Miku and three Mittens) with secondary
  motion. Compare `secondary_motion`, `spring_*` and skinning phases with
  `GraphicsSettings.secondary_motion.toggle(false)`.
- MMS callbacks: the squad's per-frame work (aim springs, paths, flight)
  and the rifle's tick while firing; see `callback_invoke` and the
  hottest callbacks (`update_cpu_profile` snapshot `callbacks`).
- Plasma bolts: each builds 12 splats, a clip and Transitions at launch (7
  a second while firing). Compare `fire` with `look` for both update and
  record time; recycling bolts is the listed next step if it shows.
- Transparent pass: additive glow splats (lamps, headlights, bolts,
  muzzle halos, explosions) are full-screen-ish quads when close; compare
  `transparency_resolve`/transparent passes between segments.
- Grass: the tuft search runs per pixel over the ground; check the opaque
  pass while looking out over the street.
- Four trucks with turrets and three roofs of props: draw counts in
  `sample_draws`.

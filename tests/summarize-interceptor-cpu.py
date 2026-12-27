"""Where the CPU goes on interceptor.mms: a baseline run versus an NPC run.

Usage: summarize-interceptor-cpu.py BASE.json NPC.json [OUT.md]

Reads the per-frame BASE.frames.json and NPC.frames.json written by
profile_ship_stereo with SHIP_PROFILE_UPDATE_TIMINGS=1 and writes a Markdown
report (default: cpu.md next to NPC.json). Every table is ms per frame unless
noted, sorted by the NPC run's extra cost.

Nesting (update_cpu_profile.rs): the five universe phases cover all of
scene.update; the system phases split systems_tick_total and the final_*
phases split final_commands. Callback lease and
host phases are cross-cutting: callbacks are serviced wherever queued
(during the tick and in runtime_callbacks), and host time nests inside
callback_invoke, so interpreter time is callback_invoke minus host time.
Deferred visual-phase callbacks are not timed.
"""
import collections
import json
import pathlib
import statistics
import sys

UNIVERSE = ["universe_start", "systems_tick_total", "runtime_callbacks", "final_commands", "universe_tail"]
SYSTEMS = ["input_and_signals", "gltf_imports_and_flush", "pre_frame_flush", "frame_tick_dispatch",
           "visualization_audio_clock", "animation", "transitions", "transform_operators",
           "transform_tick", "initial_skinning", "initial_bvh", "climbing_prepare", "velocity_integrate",
           "velocity_command_flush", "velocity_contacts", "camera_xr", "xr_input_and_contact", "ray_gesture_input",
           "avatar_ik_and_flush", "hand_tracking", "secondary_motion", "spring_propagation",
           "spring_visuals_and_skinning", "layout_and_final_flush", "visual_publication",
           "debug_visualizations", "layout", "selection_overlays", "lod", "renderables_particles_text",
           "zone_observation", "publish_signals", "lights_and_cameras", "physics_visuals_once",
           "animation_signals", "animation_command_flush", "capsule_prepare", "static_contact",
           "contact_propagation", "path_step", "path_propagation", "carry_riders", "step_capsules",
           "contact_index_sync"]
FINAL = ["final_command_flush", "final_signal_drain", "final_command_flush_after_signals",
         "final_material_audio_settings"]
CALLBACK = ["callback_lease_enter", "callback_invoke", "callback_lease_exit"]
HOST = ["host_query", "host_validation", "host_method", "host_other"]
COUNTERS = ["callbacks", "host queries", "host validations", "validated handles", "host methods",
            "other host requests", "pickup queries", "VelocityChanged callbacks",
            "world queries (World::run_query, any caller)",
            "transform_changed calls", "propagate_subtree nodes visited (tree path skips data leaves)",
            "BVH refit-queue nodes visited (renderables and zones queued on the tree path)", "light/skin ancestor-index rebuilds",
            "batched transform changes skipped (ancestor covers them)",
            "light/skin subtree walks (index stale after its one rebuild)",
            "transform tree rebuilds",
            "propagations walking the world (transform tree stale after its one rebuild)"]
FRAME = ["update_ms", "prepare_ms", "record_submit_ms", "wait_ms", "gpu_graphics_ms", "deformation_cpu_ms"]


def stats(values):
    values = sorted(values)
    if not values:
        return {"mean": 0.0, "median": 0.0, "p95": 0.0, "max": 0.0}
    return {"mean": statistics.mean(values), "median": values[len(values) // 2],
            "p95": values[int(0.95 * (len(values) - 1))], "max": values[-1]}


class Run:
    def __init__(self, path):
        self.path = path
        self.report = json.loads(path.read_text())
        self.rows = json.loads(path.with_suffix(".frames.json").read_text())
        if not self.rows or not self.rows[0].get("update_profile"):
            sys.exit(f"{path}: no per-frame update profile; rerun with SHIP_PROFILE_UPDATE_TIMINGS=1")
        self.n = len(self.rows)

    def series(self, get):
        return [get(row) or 0.0 for row in self.rows]

    def stage(self, name):
        return self.series(lambda r: r["update_profile"]["stages_ms"].get(name))

    def cpu_work(self):
        return self.series(lambda r: r["update_ms"] + r["prepare_ms"] + r["record_submit_ms"])

    def callbacks(self):
        """label -> (calls per frame, ms per frame); labels are stable across runs, ids are not."""
        totals = collections.defaultdict(lambda: [0, 0.0])
        for row in self.rows:
            for sample in row["update_profile"]["callbacks"]:
                label = sample.get("label") or f"callback {sample['id']}"
                totals[label][0] += sample["count"]
                totals[label][1] += sample["ms"]
        return {label: (count / self.n, ms / self.n) for label, (count, ms) in totals.items()}

    def transform_sites(self):
        """call site -> per-frame (calls, propagate nodes, BVH nodes, ms) of SystemWorld::transform_changed."""
        keys = ("count", "propagate_nodes", "bvh_nodes", "ms", "rewalked_nodes")
        totals = collections.defaultdict(lambda: [0.0] * len(keys))
        for row in self.rows:
            for sample in row["update_profile"].get("transform_change_sites", []):
                total = totals[sample["site"]]
                for i, key in enumerate(keys):
                    total[i] += sample.get(key, 0)
        return {site: tuple(v / self.n for v in total) for site, total in totals.items()}

    def query_sites(self):
        """call site -> per-frame (calls, ms, first selector) of World selector queries."""
        totals = collections.defaultdict(lambda: [0.0, 0.0, ""])
        for row in self.rows:
            for sample in row["update_profile"].get("world_query_sites", []):
                total = totals[sample["site"]]
                total[0] += sample["count"]
                total[1] += sample["ms"]
                total[2] = total[2] or sample.get("selector", "")
        return {site: (c / self.n, ms / self.n, sel) for site, (c, ms, sel) in totals.items()}

    def spring_rebinds(self):
        """(trigger, component) -> per-frame SecondaryMotion chain rebinds."""
        totals = collections.defaultdict(float)
        for row in self.rows:
            for sample in row["update_profile"].get("secondary_motion_rebinds", []):
                totals[(sample["trigger"], sample["component"])] += sample["count"]
        return {key: count / self.n for key, count in totals.items()}

    def transform_targets(self):
        """component label -> per-frame (calls, propagate nodes) of SystemWorld::transform_changed."""
        totals = collections.defaultdict(lambda: [0.0, 0.0])
        for row in self.rows:
            for sample in row["update_profile"].get("transform_change_targets", []):
                totals[sample["target"]][0] += sample["count"]
                totals[sample["target"]][1] += sample["propagate_nodes"]
        return {name: (c / self.n, n / self.n) for name, (c, n) in totals.items()}

    def record_stages(self):
        names = sorted({name for row in self.rows for name in row.get("cpu_record_stages_ms", {})})
        return {name: self.series(lambda r, name=name: r.get("cpu_record_stages_ms", {}).get(name)) for name in names}


def fmt(value, digits=3):
    return f"{value:.{digits}f}"


def delta_table(title, names, base, npc, note=None, top=None):
    """names -> (base series, npc series); columns: base/NPC mean, delta, NPC p95 and max."""
    rows = []
    for name in names:
        b, n = stats(base[name]), stats(npc[name])
        rows.append((n["mean"] - b["mean"], name, b, n))
    rows.sort(key=lambda r: -r[0])
    if top:
        rows = [r for r in rows if abs(r[0]) >= 0.005 or r[3]["mean"] >= 0.05][:top]
    lines = [f"### {title}", ""] + ([note, ""] if note else [])
    lines += ["| Stage | Base mean | NPC mean | Δ mean | Base p95 | NPC p95 | NPC max |", "|---|---|---|---|---|---|---|"]
    for d, name, b, n in rows:
        lines.append(f"| {name} | {fmt(b['mean'])} | {fmt(n['mean'])} | **{d:+.3f}** | {fmt(b['p95'])} | "
                     f"{fmt(n['p95'])} | {fmt(n['max'])} |")
    return lines + [""]


def spike_frames(run, fraction=0.05):
    """Mean stage time over the slowest frames by CPU work, against the run's own mean."""
    work = run.cpu_work()
    cut = sorted(work)[int((1 - fraction) * (len(work) - 1))]
    slow = [i for i, w in enumerate(work) if w >= cut]
    out = []
    for name in UNIVERSE + SYSTEMS + FINAL + CALLBACK + HOST:
        values = run.stage(name)
        overall = statistics.mean(values)
        spike = statistics.mean(values[i] for i in slow)
        out.append((spike - overall, name, overall, spike))
    for key in ("prepare_ms", "record_submit_ms"):
        values = run.series(lambda r, key=key: r.get(key))
        out.append((statistics.mean(values[i] for i in slow) - statistics.mean(values), key,
                    statistics.mean(values), statistics.mean(values[i] for i in slow)))
    out.sort(key=lambda r: -r[0])
    return cut, len(slow), out


def counters(run):
    totals = [0.0] * len(COUNTERS)
    steps = 0.0
    for row in run.rows:
        for i, value in enumerate(row["update_profile"]["host_counters"][:len(COUNTERS)]):
            totals[i] += value
        steps += row["update_profile"].get("velocity_steps", 0)
    return [t / run.n for t in totals], steps / run.n


def revision_changes(run):
    """Mean query_revision bumps per update and the fraction of updates with any."""
    values = [r["query_revision_changes"] for r in run.rows if "query_revision_changes" in r]
    if not values:
        return None
    return statistics.mean(values), sum(1 for v in values if v) / len(values)


def main(base_path, npc_path, out_path):
    base, npc = Run(base_path), Run(npc_path)
    lines = ["# Interceptor CPU: "
             f"{base.report.get('interceptor_npcs')} vs {npc.report.get('interceptor_npcs')} NPCs", ""]
    lines.append(f"Base `{base_path.name}` ({base.n} frames, {base.report.get('npcs_present')} NPC frames present), "
                 f"NPC `{npc_path.name}` ({npc.n} frames, {npc.report.get('npcs_present')} present). "
                 f"MSAA {npc.report.get('msaa')}, bloom {'on' if npc.report.get('bloom_active') else 'off'}, "
                 f"motion `{npc.report.get('motion')}`, {npc.report.get('gpu')}. ms per frame; Δ = NPC − base.")
    for run in (base, npc):
        held = run.report.get("weapon_held_fraction")
        rockets = run.report.get("rockets") or {}
        requested, present = run.report.get("interceptor_npcs") or 0, run.report.get("npcs_present") or 0
        if rockets:
            lines.append(f"\n`{run.path.name}`: {rockets['fired']} of {rockets['due']} scheduled rockets fired.")
        if held is not None and held < 0.9:
            lines.append(f"\n⚠ `{run.path.name}`: launcher held in only {held:.0%} of frames.")
        if present < requested:
            lines.append(f"\n⚠ `{run.path.name}`: {requested} NPCs requested, {present} present at the end; "
                         "deltas may cover fewer NPCs.")
    lines.append("")

    # Frame budget. CPU work excludes the GPU-completion wait.
    budget = {key: (base.series(lambda r, k=key: r.get(k)), npc.series(lambda r, k=key: r.get(k))) for key in FRAME}
    budget["cpu_work (update+prepare+record)"] = (base.cpu_work(), npc.cpu_work())
    lines += delta_table("Frame budget", list(budget), {k: v[0] for k, v in budget.items()},
                         {k: v[1] for k, v in budget.items()},
                         note="`wait_ms` is the CPU blocked on GPU completion; it is not CPU work.")

    # Update tree.
    stage = lambda run, names: {name: run.stage(name) for name in names}
    covered = lambda run: [sum(v) for v in zip(*stage(run, UNIVERSE).values())]
    un_base = [u - c for u, c in zip(base.series(lambda r: r["update_ms"]), covered(base))]
    un_npc = [u - c for u, c in zip(npc.series(lambda r: r["update_ms"]), covered(npc))]
    b, n = stage(base, UNIVERSE), stage(npc, UNIVERSE)
    b["(update_ms not covered)"], n["(update_ms not covered)"] = un_base, un_npc
    lines += delta_table("Update: universe phases", list(b), b, n,
                         note="These sum to update_ms; the last row is timer overhead and sync_repl outside the marks.")
    lines += delta_table("Update: systems tick", SYSTEMS, stage(base, SYSTEMS), stage(npc, SYSTEMS),
                         note="Splits systems_tick_total. Rows with no time in either run are omitted.", top=len(SYSTEMS))
    lines += delta_table("Update: final command processing", FINAL, stage(base, FINAL), stage(npc, FINAL),
                         note="Splits final_commands: queued script/system commands, the signal drain they "
                              "trigger, commands queued by those handlers, then material/audio/settings upkeep.")

    # Scripts: callback service, host requests and interpreter.
    b, n = stage(base, CALLBACK + HOST), stage(npc, CALLBACK + HOST)
    for run, d in ((base, b), (npc, n)):
        host = [sum(v) for v in zip(*(d[h] for h in HOST))]
        d["interpreter (invoke − host)"] = [i - h for i, h in zip(d["callback_invoke"], host)]
    lines += delta_table("Scripts: callback service (cross-cutting)", list(b), b, n,
                         note="Lease and host time occur inside the tick and runtime_callbacks phases above.")
    (cb, steps_b), (cn, steps_n) = counters(base), counters(npc)
    lines += ["### Script and physics counts per frame", "", "| Count | Base | NPC | Δ |", "|---|---|---|---|"]
    for i, name in enumerate(COUNTERS):
        lines.append(f"| {name} | {cb[i]:.1f} | {cn[i]:.1f} | **{cn[i] - cb[i]:+.1f}** |")
    lines += [f"| velocity steps | {steps_b:.1f} | {steps_n:.1f} | **{steps_n - steps_b:+.1f}** |"]
    rev_b, rev_n = revision_changes(base), revision_changes(npc)
    if rev_b and rev_n:
        lines.append(f"| query_revision changes | {rev_b[0]:.1f} | {rev_n[0]:.1f} | **{rev_n[0] - rev_b[0]:+.1f}** |")
        lines.append(f"| frames with a query_revision change | {rev_b[1]:.0%} | {rev_n[1]:.0%} | "
                     f"**{rev_n[1] - rev_b[1]:+.0%}** |")
    lines.append("")

    sites_b, sites_n = base.transform_sites(), npc.transform_sites()
    if sites_b or sites_n:
        zero = (0, 0, 0, 0, 0)
        sites = sorted(set(sites_b) | set(sites_n), key=lambda k: -sites_n.get(k, zero)[3])
        lines += ["### transform_changed by call site (per frame)", "",
                  "Nodes are those visited by propagate_subtree and the BVH refit queue; "
                  "ms is the whole call (propagation, lights, skinning, BVH). Re-walked: "
                  "propagate nodes a call on a descendant had already walked earlier in the "
                  "frame (upper bound).", "",
                  "| Call site | Base calls | NPC calls | NPC propagate nodes | NPC nodes/call | "
                  "NPC re-walked | NPC BVH nodes | Base ms | NPC ms |",
                  "|---|---|---|---|---|---|---|---|---|"]
        for site in sites[:20]:
            b, n = sites_b.get(site, zero), sites_n.get(site, zero)
            per_call = n[1] / n[0] if n[0] else 0
            lines.append(f"| `{site}` | {b[0]:.1f} | {n[0]:.1f} | {n[1]:.0f} | {per_call:.0f} | "
                         f"{n[4]:.0f} | {n[2]:.0f} | {fmt(b[3])} | {fmt(n[3])} |")
        lines.append("")

    queries_b, queries_n = base.query_sites(), npc.query_sites()
    if queries_n:
        zero = (0, 0, "")
        sites = sorted(set(queries_b) | set(queries_n), key=lambda k: -queries_n.get(k, zero)[0])
        lines += ["### World queries by call site (top 25 by NPC calls, per frame)", "",
                  "`find_component`, `find_all_components` and `component_matches_selector`; "
                  "the site is the first caller outside the query helpers (closures stop "
                  "`#[track_caller]`). Selector is the first one the site ran.", "",
                  "| Call site | Selector | Base calls | NPC calls | Δ calls | Base ms | NPC ms |",
                  "|---|---|---|---|---|---|---|"]
        for site in sites[:25]:
            b, n = queries_b.get(site, zero), queries_n.get(site, zero)
            selector = (n[2] or b[2]).replace("|", "\\|")[:60]
            lines.append(f"| `{site}` | `{selector}` | {b[0]:.1f} | {n[0]:.1f} | "
                         f"**{n[0] - b[0]:+.1f}** | {fmt(b[1])} | {fmt(n[1])} |")
        lines.append("")

    rebinds_b, rebinds_n = base.spring_rebinds(), npc.spring_rebinds()
    if rebinds_b or rebinds_n:
        keys = sorted(set(rebinds_b) | set(rebinds_n), key=lambda k: -rebinds_n.get(k, 0))
        lines += ["### SecondaryMotion chain rebinds (top 20 by NPC, per frame)", "",
                  "Each rebind resolves the chain's selectors against the avatar's GLTF nodes. "
                  "Trigger is the hook that ran it; component is what the hook was called for.", "",
                  "| Trigger | Component | Base | NPC |", "|---|---|---|---|"]
        for trigger, name in keys[:20]:
            lines.append(f"| {trigger} | `{name}` | {rebinds_b.get((trigger, name), 0):.2f} | "
                         f"{rebinds_n.get((trigger, name), 0):.2f} |")
        lines.append("")

    targets_b, targets_n = base.transform_targets(), npc.transform_targets()
    if targets_n:
        names = sorted(set(targets_b) | set(targets_n), key=lambda k: -targets_n.get(k, (0, 0))[1])
        lines += ["### transform_changed targets (top 25 by NPC propagate nodes, per frame)", "",
                  "Component label, or type and nearest labelled ancestor; same-named "
                  "components (one per avatar) add up.", "",
                  "| Target | Base calls | NPC calls | Base nodes | NPC nodes | NPC nodes/call |",
                  "|---|---|---|---|---|---|"]
        for name in names[:25]:
            (bc, bn), (nc, nn) = targets_b.get(name, (0, 0)), targets_n.get(name, (0, 0))
            per_call = nn / nc if nc else 0
            lines.append(f"| `{name}` | {bc:.1f} | {nc:.1f} | {bn:.0f} | {nn:.0f} | {per_call:.0f} |")
        lines.append("")

    cbs_b, cbs_n = base.callbacks(), npc.callbacks()
    labels = sorted(set(cbs_b) | set(cbs_n),
                    key=lambda l: -(cbs_n.get(l, (0, 0))[1] - cbs_b.get(l, (0, 0))[1]))
    lines += ["### Callbacks by label (top 25 by Δ ms)", "",
              "Each NPC's handlers share a label, so calls add up across NPCs.", "",
              "| Callback | Base calls | NPC calls | Base ms | NPC ms | Δ ms | NPC µs/call |",
              "|---|---|---|---|---|---|---|"]
    for label in labels[:25]:
        (bc, bm), (nc, nm) = cbs_b.get(label, (0, 0)), cbs_n.get(label, (0, 0))
        per_call = 1000 * nm / nc if nc else 0
        lines.append(f"| `{label}` | {bc:.1f} | {nc:.1f} | {fmt(bm)} | {fmt(nm)} | **{nm - bm:+.3f}** | {per_call:.1f} |")
    lines.append("")

    # Render CPU.
    rb, rn = base.record_stages(), npc.record_stages()
    names = sorted(set(rb) | set(rn))
    zero = [0.0]
    lines += delta_table("Render CPU: record/submit stages", names, {k: rb.get(k, zero) for k in names},
                         {k: rn.get(k, zero) for k in names})
    extra = {
        "dirty deformation jobs": (base.series(lambda r: r.get("dirty_jobs")), npc.series(lambda r: r.get("dirty_jobs"))),
        "draw calls": tuple(run.series(lambda r: sum(g.get("calls", 0) for g in r["draws"].values())) for run in (base, npc)),
        "world components": tuple(run.series(lambda r: r.get("world_component_count")) for run in (base, npc)),
        "instance buffer instances written": tuple(run.series(lambda r: (r.get("instance_buffer_uploads") or [0, 0])[1])
                                                   for run in (base, npc)),
    }
    lines += ["### Render counts per frame", "", "| Count | Base | NPC | Δ |", "|---|---|---|---|"]
    for name, (b_values, n_values) in extra.items():
        bm, nm = statistics.mean(b_values), statistics.mean(n_values)
        lines.append(f"| {name} | {bm:.1f} | {nm:.1f} | **{nm - bm:+.1f}** |")
    lines.append("")

    # Spikes: what grows in the slowest 5% of NPC frames.
    for run in (npc, base):
        cut, count, rows = spike_frames(run)
        lines += [f"### Slowest 5% of `{run.path.name}` frames (CPU work ≥ {cut:.2f} ms, {count} frames)", "",
                  "| Stage | All-frame mean | Spike-frame mean | Excess |", "|---|---|---|---|"]
        for excess, name, overall, spike in rows[:10]:
            lines.append(f"| {name} | {fmt(overall)} | {fmt(spike)} | **{excess:+.3f}** |")
        lines.append("")

    out_path.write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    print(f"Saved {out_path}")


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    base_path, npc_path = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    main(base_path, npc_path, pathlib.Path(sys.argv[3]) if len(sys.argv) > 3 else npc_path.parent / "cpu.md")

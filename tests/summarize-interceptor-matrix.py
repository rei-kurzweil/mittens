"""Tabulate tests/profile-interceptor-matrix.sh reports into results.md and results.csv.

CPU work is update + prepare + record/submit. The capture waits for the GPU
after each frame (wait), so the old "frame total" counted GPU time as CPU time;
it stays in the CSV as frame_total_mean_ms for comparison with earlier runs.
"""
import csv
import json
import pathlib
import statistics
import sys

MSAA_ORDER = ["off", "2x", "4x"]
FIELDS = ["npcs", "npcs_present", "msaa", "bloom", "gpu_mean_ms", "gpu_p95_ms", "cpu_work_mean_ms",
          "cpu_work_p95_ms", "update_mean_ms", "prepare_mean_ms", "record_mean_ms", "wait_mean_ms",
          "frame_total_mean_ms", "limit", "est_fps", "draws", "weapon_held", "rockets", "gpu", "extent"]
CPU_PARTS = ("update_ms", "prepare_ms", "record_submit_ms")


def metric(timing, key, stat):
    value = timing.get(key, {}).get(stat)
    return None if value is None else round(value, 3)


def cpu_work(path, timing):
    """Mean and p95 of per-frame update + prepare + record; p95 needs the frames file."""
    frames = path.with_suffix(".frames.json")
    if frames.exists():
        work = sorted(sum(row[key] for key in CPU_PARTS) for row in json.loads(frames.read_text()))
        return round(statistics.mean(work), 3), round(work[int(0.95 * (len(work) - 1))], 3)
    parts = [metric(timing, key, "mean_ms") for key in CPU_PARTS]
    return (None if None in parts else round(sum(parts), 3)), None


def main(out):
    rows = []
    for path in sorted(out.glob("*.json")):
        if path.name.endswith(".frames.json") or path.name.startswith("vantage-"):
            continue
        report = json.loads(path.read_text())
        timing = report["timing"]
        held = report.get("weapon_held_fraction")
        work_mean, work_p95 = cpu_work(path, timing)
        gpu_mean = metric(timing, "gpu_graphics_ms", "mean_ms")
        limit = est_fps = None
        if work_mean and gpu_mean:
            limit = "CPU" if work_mean >= gpu_mean else "GPU"
            est_fps = round(1000.0 / max(work_mean, gpu_mean), 1)
        rows.append({
            "npcs": report.get("interceptor_npcs"),
            "msaa": report.get("msaa"),
            "bloom": "on" if report.get("bloom_active") else "off",
            "gpu_mean_ms": gpu_mean,
            "gpu_p95_ms": metric(timing, "gpu_graphics_ms", "p95_ms"),
            "cpu_work_mean_ms": work_mean,
            "cpu_work_p95_ms": work_p95,
            "update_mean_ms": metric(timing, "update_ms", "mean_ms"),
            "prepare_mean_ms": metric(timing, "prepare_ms", "mean_ms"),
            "record_mean_ms": metric(timing, "record_submit_ms", "mean_ms"),
            "wait_mean_ms": metric(timing, "wait_ms", "mean_ms"),
            "frame_total_mean_ms": metric(timing, "total_ms", "mean_ms"),
            "limit": limit,
            "est_fps": est_fps,
            "npcs_present": report.get("npcs_present"),
            "draws": sum(group.get("calls", 0) for group in (report.get("sample_draws") or {}).values()),
            "weapon_held": None if held is None else round(held, 3),
            "rockets": None if not report.get("rockets") else f"{report['rockets']['fired']}/{report['rockets']['due']}",
            "gpu": report.get("gpu"),
            "extent": "x".join(str(v) for v in report.get("extent", [])),
            "stages": {name: summary.get("mean_ms", 0.0)
                       for name, summary in (report.get("update_stages_ms") or {}).items()},
        })
    rows.sort(key=lambda r: (r["npcs"] or 0,
                             MSAA_ORDER.index(r["msaa"]) if r["msaa"] in MSAA_ORDER else 9,
                             r["bloom"]))
    with open(out / "results.csv", "w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=FIELDS, extrasaction="ignore")
        writer.writeheader()
        writer.writerows(rows)
    lines = ["| NPCs (present) | MSAA | Bloom | GPU mean | GPU p95 | CPU work | CPU p95 | Update | Prepare | Record | GPU wait | Limit | Est. fps | Draws | Launcher held | Rockets |",
             "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for r in rows:
        held = "-" if r["weapon_held"] is None else f"{r['weapon_held']:.0%}"
        lines.append(f"| {r['npcs']} ({r['npcs_present']}) | {r['msaa']} | {r['bloom']} | {r['gpu_mean_ms']} | {r['gpu_p95_ms']} | "
                     f"{r['cpu_work_mean_ms']} | {r['cpu_work_p95_ms']} | {r['update_mean_ms']} | {r['prepare_mean_ms']} | "
                     f"{r['record_mean_ms']} | {r['wait_mean_ms']} | {r['limit']} | {r['est_fps']} | {r['draws']} | {held} | {r['rockets'] or '-'} |")
    if rows:
        lines += ["", f"GPU: {rows[0]['gpu']}, per-eye extent {rows[0]['extent']}; ms per stereo frame. "
                  "CPU work = update + prepare + record/submit, excluding the wait for GPU completion. "
                  "Est. fps = 1000 / max(CPU work, GPU mean), headless."]
    # Where update time goes as NPCs are added: one run per NPC count.
    by_npcs = {}
    for r in rows:
        if r["stages"] and (r["npcs"] not in by_npcs or (r["msaa"], r["bloom"]) == ("4x", "off")):
            by_npcs[r["npcs"]] = r
    if by_npcs:
        lines += ["", "Top update stages (mean ms; MSAA 4x, bloom off where available):", ""]
        for npcs in sorted(by_npcs):
            top = sorted(by_npcs[npcs]["stages"].items(), key=lambda item: -item[1])[:8]
            lines.append(f"- {npcs} NPCs: " + ", ".join(f"{name} {ms:.2f}" for name, ms in top))
    (out / "results.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    print(f"\nSaved {out / 'results.md'} and {out / 'results.csv'}")


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]))

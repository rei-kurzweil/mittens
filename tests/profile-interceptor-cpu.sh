#!/usr/bin/env bash
# Interceptor CPU drill-down: 0 versus 2 NPCs with the same graphics settings
# and the interceptor_play fixture (scripted grab, walk, look, one rocket every 10 s), with
# per-frame update stage, callback and render-record timings.
# Results: $OUT/cpu.md (summarize-interceptor-cpu.py) plus JSON and logs.
#
# PERF=1 also samples each run with perf (call graphs, line tables in the
# release build) and writes $OUT/<run>.perf.txt (self time per symbol, short
# names via perf-flat.py) and
# $OUT/<run>.perf-callers.txt (nearest callers of symbols above 0.9%).
# Timers stay on in that mode; their overhead is small next to NPC logic.
# PERF_CALLGRAPH picks the unwinder (default dwarf,16384); lbr uses the Intel
# branch stack, which works without frame pointers but keeps ~32 frames.
# CONNECT=1 connects the range to a loopback peer that never answers, so the
# network links run as on a host with one client (NPC poses at 20 Hz).
# REUSE=1 skips capture and summarizes existing $OUT/npcs{0,2}-*.json, e.g.
# OUT=/tmp/interceptor-matrix REUSE=1 for a matrix run.
# OUT defaults to target/ (on disk): a PERF=1 run writes about 2 GB of
# perf.data, which fills a RAM-backed /tmp after a few runs.
set -euo pipefail

cd "$(dirname "$0")/.."

FRAMES="${FRAMES:-4500}"
WARMUP="${WARMUP:-300}"
SIZE="${SIZE:-1920}"
MSAA="${MSAA:-4x}"
BLOOM="${BLOOM:-off}"
BASE_NPCS="${BASE_NPCS:-0}"
NPCS="${NPCS:-2}"
OUT="${OUT:-target/interceptor-cpu}"
mkdir -p "$OUT"

name() { echo "npcs$1-msaa${MSAA}-bloom${BLOOM}"; }

if [ "${REUSE:-0}" != 1 ]; then
    if [ "${PERF:-0}" = 1 ]; then
        export CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
    fi
    binary=$(cargo test --release --lib profile_ship_stereo --no-run --message-format=json \
        | python3 -c 'import json,sys
for line in sys.stdin:
    m = json.loads(line)
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m["profile"]["test"]:
        print(m["executable"])' | tail -n1)
    for npcs in "$BASE_NPCS" "$NPCS"; do
        run=$(name "$npcs")
        echo "== $run"
        wrap=()
        if [ "${PERF:-0}" = 1 ]; then
            wrap=(perf record -F 999 --call-graph "${PERF_CALLGRAPH:-dwarf,16384}" -o "$OUT/$run.perf.data" --)
        fi
        env SHIP_PROFILE_SOURCE=examples/interceptor.mms SHIP_PROFILE_ROOM=interceptor \
            SHIP_PROFILE_CASE=full SHIP_PROFILE_MOTION=interceptor_play \
            SHIP_PROFILE_MSAA="$MSAA" SHIP_PROFILE_BLOOM="$BLOOM" SHIP_PROFILE_INTERCEPTOR_NPCS="$npcs" \
            SHIP_PROFILE_INTERCEPTOR_CONNECT="${CONNECT:-0}" \
            SHIP_PROFILE_WIDTH="$SIZE" SHIP_PROFILE_HEIGHT="$SIZE" \
            SHIP_PROFILE_GPU_PASSES=1 SHIP_PROFILE_UPDATE_TIMINGS=1 \
            SHIP_PROFILE_WARMUP="$WARMUP" SHIP_PROFILE_FRAMES="$FRAMES" \
            SHIP_PROFILE_OUTPUT="$OUT/$run.json" \
            "${wrap[@]}" "$binary" profile_ship_stereo --ignored --nocapture \
            > "$OUT/$run.log" 2>&1 || { echo "   failed, see $OUT/$run.log"; exit 1; }
        grep -h "WARNING\|INTERCEPTOR_GRAB\|INTERCEPTOR_NPCS" "$OUT/$run.log" || true
        if [ "${PERF:-0}" = 1 ]; then
            # Includes load and warm-up; the stage tables cover sampled frames only.
            # perf.txt: flat self time per symbol. perf-callers.txt: who calls the top
            # ones, nearest caller first (callee order), for symbols above 0.9%.
            python3 "$(dirname "$0")/perf-flat.py" "$OUT/$run.perf.data" 80 > "$OUT/$run.perf.txt"
            perf report -i "$OUT/$run.perf.data" --no-children --sort symbol -g callee,0.5 \
                --no-inline --percent-limit 0.9 --stdio 2>/dev/null | grep -v '^$' > "$OUT/$run.perf-callers.txt"
            echo "   perf: $OUT/$run.perf.txt, $OUT/$run.perf-callers.txt"
        fi
    done
fi

python3 "$(dirname "$0")/summarize-interceptor-cpu.py" \
    "$OUT/$(name "$BASE_NPCS").json" "$OUT/$(name "$NPCS").json" "$OUT/cpu.md"

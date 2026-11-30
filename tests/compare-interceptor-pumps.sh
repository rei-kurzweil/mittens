#!/usr/bin/env bash
# Interceptor script cost before and after one FrameTick drives every NPC link
# (2dfb8350). Both runs use the current build; "before" swaps in the two .mms
# files from 375879dc (one FrameTick per link) and restores them afterwards.
# CONNECT=1 so the links run as on a host with a client.
# Results: target/pumps-compare.md (Base = before, NPC = after).
set -euo pipefail

cd "$(dirname "$0")/.."

FILES=(assets/components/network/npc_replication.mms assets/components/targets/interceptor_range.mms)
BEFORE=375879dc

if ! git diff --quiet -- "${FILES[@]}" || ! git diff --cached --quiet -- "${FILES[@]}"; then
    echo "${FILES[*]} have local changes; commit or restore them first." >&2
    exit 1
fi

restore() { git checkout HEAD -- "${FILES[@]}"; }
trap restore EXIT

echo "== before (per-link FrameTick, $BEFORE)"
git checkout "$BEFORE" -- "${FILES[@]}"
CONNECT=1 OUT=target/pumps-before tests/profile-interceptor-cpu.sh

echo "== after (one FrameTick, HEAD)"
restore
CONNECT=1 OUT=target/pumps-after tests/profile-interceptor-cpu.sh

run=npcs2-msaa4x-bloomoff
python3 tests/summarize-interceptor-cpu.py \
    "target/pumps-before/$run.json" "target/pumps-after/$run.json" target/pumps-compare.md
echo "== target/pumps-compare.md (Base = before, NPC = after)"

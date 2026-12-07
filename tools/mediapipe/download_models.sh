#!/usr/bin/env bash
# Download the Pose Landmarker models into tools/mediapipe/models (shared by
# the native sidecar and the browser page). --heavy adds the heavy model.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
models="$here/models"
model_url="https://storage.googleapis.com/mediapipe-models/pose_landmarker"
variants=(lite full)
[[ "${1:-}" == "--heavy" ]] && variants+=(heavy)

mkdir -p "$models"
for variant in "${variants[@]}"; do
    file="$models/pose_landmarker_$variant.task"
    if [[ ! -s "$file" ]]; then
        echo "Downloading pose_landmarker_$variant"
        curl -fL --retry 3 -o "$file.part" \
            "$model_url/pose_landmarker_$variant/float16/latest/pose_landmarker_$variant.task"
        mv "$file.part" "$file"
    fi
done

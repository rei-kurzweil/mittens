#!/usr/bin/env bash
# Install the MediaPipe body-tracking sidecar into tools/mediapipe/.venv and
# download the Pose Landmarker models into tools/mediapipe/models.
#
# MediaPipe publishes wheels for a limited range of Python versions, often
# behind the newest release. This script uses $MEDIAPIPE_PYTHON if set, else
# the newest python3.12/3.11/3.10 it finds, else uv to fetch Python 3.12,
# else plain python3.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
venv="$here/.venv"
models="$here/models"
model_url="https://storage.googleapis.com/mediapipe-models/pose_landmarker"

pick_python() {
    if [[ -n "${MEDIAPIPE_PYTHON:-}" ]]; then
        echo "$MEDIAPIPE_PYTHON"
        return
    fi
    for candidate in python3.12 python3.11 python3.10; do
        if command -v "$candidate" >/dev/null; then
            echo "$candidate"
            return
        fi
    done
    echo ""
}

if [[ ! -x "$venv/bin/python" ]]; then
    python="$(pick_python)"
    if [[ -n "$python" ]]; then
        echo "Creating $venv with $python"
        "$python" -m venv "$venv"
    elif command -v uv >/dev/null; then
        echo "Creating $venv with uv (Python 3.12)"
        uv venv --python 3.12 --seed "$venv"
    else
        echo "No python3.12/3.11/3.10 or uv found; trying python3 ($(python3 --version 2>&1))."
        echo "If mediapipe fails to install, install uv (Manjaro/Arch: sudo pacman -S uv) and rerun."
        python3 -m venv "$venv"
    fi
fi

"$venv/bin/python" -m pip install --upgrade pip
"$venv/bin/python" -m pip install -r "$here/requirements.txt"

mkdir -p "$models"
for variant in lite full; do
    file="$models/pose_landmarker_$variant.task"
    if [[ ! -s "$file" ]]; then
        echo "Downloading pose_landmarker_$variant"
        curl -fL --retry 3 -o "$file.part" \
            "$model_url/pose_landmarker_$variant/float16/latest/pose_landmarker_$variant.task"
        mv "$file.part" "$file"
    fi
done
if [[ "${1:-}" == "--heavy" && ! -s "$models/pose_landmarker_heavy.task" ]]; then
    curl -fL --retry 3 -o "$models/pose_landmarker_heavy.task.part" \
        "$model_url/pose_landmarker_heavy/float16/latest/pose_landmarker_heavy.task"
    mv "$models/pose_landmarker_heavy.task.part" "$models/pose_landmarker_heavy.task"
fi

"$venv/bin/python" -c "import mediapipe, cv2; print('mediapipe', mediapipe.__version__, '| opencv', cv2.__version__)"
echo "Installed. Run: tools/mediapipe/run.sh   (or --synthetic to test without a camera)"

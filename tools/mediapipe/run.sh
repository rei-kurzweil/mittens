#!/usr/bin/env bash
# Start the body-tracking sidecar; arguments pass through to pose_sidecar.py.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
python="$here/.venv/bin/python"
if [[ ! -x "$python" ]]; then
    # --synthetic and --help need only the standard library.
    if [[ " $* " == *" --synthetic "* || " $* " == *" --help "* || " $* " == *" -h "* ]]; then
        python=python3
    else
        echo "Run tools/mediapipe/install.sh first." >&2
        exit 1
    fi
fi
exec "$python" "$here/pose_sidecar.py" "$@"

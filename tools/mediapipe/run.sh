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
# Current MediaPipe wheels abort with "Illegal instruction" on CPUs without AES-NI.
if [[ " $* " != *" --synthetic "* && -r /proc/cpuinfo ]] && ! grep -q -w aes /proc/cpuinfo; then
    cat >&2 <<'EOF'
This CPU does not report AES-NI, which current MediaPipe wheels require.
Options:
  - run the sidecar on a machine that has it and stream here:
      run.sh --engine <this-machine-ip>:7300 --bind 0.0.0.0:7301
    with MediaPipeTracking.listen("0.0.0.0:7300").from("<that-machine-ip>:7301")
  - try an older wheel (Python <= 3.12 venv):
      tools/mediapipe/.venv/bin/pip install "mediapipe==0.10.14"
Set MEDIAPIPE_SKIP_CPU_CHECK=1 to run anyway.
EOF
    [[ -n "${MEDIAPIPE_SKIP_CPU_CHECK:-}" ]] || exit 1
fi
exec "$python" "$here/pose_sidecar.py" "$@"

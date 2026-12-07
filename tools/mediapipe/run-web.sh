#!/usr/bin/env bash
# Start the browser body tracker: the bridge, then the page in a browser.
# Arguments pass through to web_bridge.py (--engine, --bind, --http, --mirror-input).
# PAGE_QUERY adds page options, e.g. PAGE_QUERY="model=full" run-web.sh
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ ! -s "$here/web/vendor/vision_bundle.mjs" ]]; then
    echo "Run tools/mediapipe/install-web.sh first." >&2
    exit 1
fi
http="127.0.0.1:7380"
args=("$@")
for ((i = 0; i < ${#args[@]}; i++)); do
    [[ "${args[i]}" == "--http" ]] && http="${args[i + 1]}"
done
python3 "$here/web_bridge.py" "$@" &
bridge=$!
trap 'kill $bridge 2>/dev/null' EXIT INT TERM
sleep 0.5
url="http://$http/${PAGE_QUERY:+?$PAGE_QUERY}"
echo "[web] opening $url (allow camera access)"
xdg-open "$url" >/dev/null 2>&1 || echo "Open $url in Chrome or Firefox."
wait $bridge

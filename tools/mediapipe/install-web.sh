#!/usr/bin/env bash
# Install the browser version of the body-tracking sidecar: MediaPipe's
# tasks-vision bundle and WebAssembly runtime into tools/mediapipe/web/vendor,
# plus the Pose Landmarker models. Needs only curl and any python3; runs on
# CPUs without AES-NI, which the native MediaPipe wheels require.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
vendor="$here/web/vendor"
version="0.10.14"
base="https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@$version"

mkdir -p "$vendor/wasm"
for file in vision_bundle.mjs \
    wasm/vision_wasm_internal.js wasm/vision_wasm_internal.wasm \
    wasm/vision_wasm_nosimd_internal.js wasm/vision_wasm_nosimd_internal.wasm; do
    if [[ ! -s "$vendor/$file" ]]; then
        echo "Downloading tasks-vision $version $file"
        curl -fL --retry 3 -o "$vendor/$file.part" "$base/$file"
        mv "$vendor/$file.part" "$vendor/$file"
    fi
done
echo "$version" > "$vendor/VERSION"

"$here/download_models.sh" "$@"
echo "Installed. Run: tools/mediapipe/run-web.sh"

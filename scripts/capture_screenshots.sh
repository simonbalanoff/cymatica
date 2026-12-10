#!/usr/bin/env bash
set -euo pipefail

if ! command -v sips >/dev/null 2>&1; then
    echo "This script needs macOS's sips utility and a graphical session." >&2
    exit 1
fi

script_dir="$(cd -- "$(dirname -- "$0")" && pwd)"
repo_dir="$(cd -- "$script_dir/.." && pwd)"
cd "$repo_dir"

cargo build --locked --release --features live --bin cymatica-live
binary="${CARGO_TARGET_DIR:-target}/release/cymatica-live"
raw_dir="output/screenshots"
image_dir="docs/screenshots"
mkdir -p "$raw_dir" "$image_dir"
capture_dir="$(mktemp -d "$raw_dir/capture.XXXXXX")"

capture() {
    local name="$1"
    shift
    "$binary" --smoke-test "$capture_dir/$name.ppm" "$@"
    if [[ ! -s "$capture_dir/$name.ppm" ]]; then
        echo "Screenshot capture failed: $name" >&2
        exit 1
    fi
    sips --resampleWidth 1600 --setProperty format png \
        "$capture_dir/$name.ppm" --out "$image_dir/$name.png" >/dev/null
    echo "Saved $image_dir/$name.png"
}

capture workspace
capture appearance --smoke-size=1040x760 --smoke-six --smoke-look
capture focus --smoke-focus

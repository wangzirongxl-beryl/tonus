#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CARGO="${HOME}/.cargo/bin/cargo"
if [ ! -x "$CARGO" ]; then
    CARGO="$(command -v cargo || true)"
fi
if [ -z "$CARGO" ] || [ ! -x "$CARGO" ]; then
    echo "ERROR: cargo binary not found" >&2
    exit 1
fi

CARGO_TARGET_OUT="${CARGO_TARGET_DIR:-$REPO_ROOT/core/target}"
"$CARGO" build --release --offline --locked \
    --manifest-path "$REPO_ROOT/core/Cargo.toml" \
    --target-dir "$CARGO_TARGET_OUT" \
    -p tonus-wasm --target wasm32-unknown-unknown

mkdir -p "$REPO_ROOT/web/public"
cp "$CARGO_TARGET_OUT/wasm32-unknown-unknown/release/tonus_wasm.wasm" "$REPO_ROOT/web/public/tonus_core.wasm"
ls -lh "$REPO_ROOT/web/public/tonus_core.wasm"

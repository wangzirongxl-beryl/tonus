#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
"$REPO_ROOT/scripts/build_wasm.sh"

WEB_DIR="$REPO_ROOT/web"
mkdir -p "$WEB_DIR/dist" "$WEB_DIR/public/contracts/i18n" "$WEB_DIR/public/audio"
cp "$REPO_ROOT/contracts/tunings_seed.json" "$WEB_DIR/public/contracts/"
cp "$REPO_ROOT/contracts/chords_seed.json" "$WEB_DIR/public/contracts/"
cp "$REPO_ROOT/contracts/rhythms_seed.json" "$WEB_DIR/public/contracts/"
cp "$REPO_ROOT/contracts/i18n/"*.json "$WEB_DIR/public/contracts/i18n/"
if [ -d "$REPO_ROOT/assets/audio" ]; then
    cp "$REPO_ROOT/assets/audio/"*.tnbank "$WEB_DIR/public/audio/" 2>/dev/null || true
fi

TSC="${HOME}/.local/share/mise/shims/tsc"
if [ ! -x "$TSC" ]; then
    TSC="$(command -v tsc || true)"
fi
if [ -z "$TSC" ] || [ ! -x "$TSC" ]; then
    echo "ERROR: tsc not found (checked ~/.local/share/mise/shims/tsc and PATH)" >&2
    exit 1
fi
"$TSC" -p "$WEB_DIR/tsconfig.json"
ls -lh "$WEB_DIR/dist/app.js" "$WEB_DIR/public/tonus_core.wasm"

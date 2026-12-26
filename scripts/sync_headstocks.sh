#!/usr/bin/env bash
# Syncs the 6 canonical 896x1200 bare-wood headstock photographs from Apple Assets.xcassets
# to Web, Android, Windows, and Linux so every native shell ships byte-identical artwork.
# Pass `--check` to fail closed if any platform copy drifts or is missing.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CHECK_ONLY=0
if [[ "$#" -gt 1 ]]; then
  echo "Usage: $0 [--check]" >&2
  exit 2
elif [[ "$#" -eq 1 ]]; then
  if [[ "$1" == "--check" ]]; then
    CHECK_ONLY=1
  else
    echo "ERR: unknown argument '$1'. Usage: $0 [--check]" >&2
    exit 2
  fi
fi

STYLES=(acoustic classical electric bass ukulele minimal)
DEST_DIRS=(
  "web/public/headstocks"
  "android/app/src/main/res/drawable-nodpi"
  "windows/Tonus.App/Assets/Headstocks"
  "linux/assets/headstocks"
)

DRIFT=0
for style in "${STYLES[@]}"; do
  src="$ROOT/apple/Shared/Assets.xcassets/headstock_${style}.imageset/headstock_${style}.jpg"
  if [[ ! -f "$src" ]]; then
    echo "ERR: missing canonical artwork $src" >&2
    exit 1
  fi
  src_sha="$(shasum -a 256 "$src" | awk '{print $1}')"
  for rel_dir in "${DEST_DIRS[@]}"; do
    dst="$ROOT/$rel_dir/headstock_${style}.jpg"
    if [[ "$CHECK_ONLY" -eq 1 ]]; then
      if [[ ! -f "$dst" ]]; then
        echo "DRIFT: missing $rel_dir/headstock_${style}.jpg" >&2
        DRIFT=1
      else
        dst_sha="$(shasum -a 256 "$dst" | awk '{print $1}')"
        if [[ "$dst_sha" != "$src_sha" ]]; then
          echo "DRIFT: $rel_dir/headstock_${style}.jpg ($dst_sha != $src_sha)" >&2
          DRIFT=1
        fi
      fi
    else
      mkdir -p "$(dirname "$dst")"
      cp -f "$src" "$dst"
    fi
  done
done

if [[ "$CHECK_ONLY" -eq 1 ]]; then
  if [[ "$DRIFT" -ne 0 ]]; then
    echo "ERR: headstock artwork drift detected (run ./scripts/sync_headstocks.sh)" >&2
    exit 1
  fi
  echo "OK: 6 canonical headstock images match across Apple/Web/Android/Windows/Linux (24 copies verified)"
else
  echo "OK: synced 6 canonical headstock images to ${#DEST_DIRS[@]} platform dirs"
fi

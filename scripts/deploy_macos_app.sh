#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DERIVED_DATA="${TONUS_DERIVED_DATA:-$ROOT_DIR/build/DerivedDataMac}"
INSTALL_PATH="${TONUS_INSTALL_PATH:-/Applications/Tonus.app}"
RESET_TCC=0

for arg in "$@"; do
  case "$arg" in
    --reset-tcc)
      RESET_TCC=1
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

pick_identity() {
  if [[ -n "${TONUS_SIGN_IDENTITY:-}" ]]; then
    echo "$TONUS_SIGN_IDENTITY"
    return 0
  fi

  local identities
  identities="$(security find-identity -v -p codesigning 2>/dev/null || true)"
  local candidates=(
    "Developer ID Application: XIAOLAI LI (G5AR6VCNMA)"
    "Apple Development: XIAOLAI LI (MAB7N46SHW)"
  )
  for c in "${candidates[@]}"; do
    if grep -Fq "\"$c\"" <<<"$identities"; then
      echo "$c"
      return 0
    fi
  done

  local fallback
  fallback="$(sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' <<<"$identities" | head -n 1)"
  if [[ -n "$fallback" ]]; then
    echo "$fallback"
    return 0
  fi
  fallback="$(sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p' <<<"$identities" | head -n 1)"
  if [[ -n "$fallback" ]]; then
    echo "$fallback"
    return 0
  fi
  return 1
}

SIGN_IDENTITY="$(pick_identity)" || {
  echo "ERROR: No valid Apple Development or Developer ID Application signing identity found in keychain." >&2
  exit 1
}
TEAM_ID="$(sed -nE 's/.*\(([A-Z0-9]{10})\).*/\1/p' <<<"$SIGN_IDENTITY")"
if [[ -z "$TEAM_ID" ]]; then
  echo "ERROR: Could not extract 10-char TeamIdentifier from identity: $SIGN_IDENTITY" >&2
  exit 1
fi

HARDENED_RUNTIME="NO"
if [[ "$SIGN_IDENTITY" == Developer\ ID\ Application:* ]]; then
  HARDENED_RUNTIME="YES"
fi

echo "==> Signing identity: $SIGN_IDENTITY (team: $TEAM_ID, hardened_runtime: $HARDENED_RUNTIME)"
"$ROOT_DIR/scripts/build_xcframework.sh"

mkdir -p "$DERIVED_DATA"
xcodebuild \
  -project "$ROOT_DIR/apple/Tonus.xcodeproj" \
  -scheme Tonus \
  -configuration Release \
  -destination 'platform=macOS' \
  -derivedDataPath "$DERIVED_DATA" \
  CODE_SIGN_STYLE=Manual \
  CODE_SIGN_IDENTITY="$SIGN_IDENTITY" \
  DEVELOPMENT_TEAM="$TEAM_ID" \
  ENABLE_HARDENED_RUNTIME="$HARDENED_RUNTIME" \
  build

BUILT_APP="$DERIVED_DATA/Build/Products/Release/Tonus.app"
if [[ ! -d "$BUILT_APP" ]]; then
  echo "ERROR: Built app not found at $BUILT_APP" >&2
  exit 1
fi

# Verify built bundle signature is non-adhoc and strict-valid
CODESIGN_INFO="$(codesign -dvv "$BUILT_APP" 2>&1)"
if grep -q "Signature=adhoc" <<<"$CODESIGN_INFO"; then
  echo "ERROR: Built app is ad-hoc signed!" >&2
  exit 1
fi
if ! grep -q "TeamIdentifier=$TEAM_ID" <<<"$CODESIGN_INFO"; then
  echo "ERROR: Expected TeamIdentifier=$TEAM_ID in codesign output" >&2
  exit 1
fi
codesign --verify --deep --strict --verbose=2 "$BUILT_APP"

PREV_WAS_ADHOC=0
if [[ -d "$INSTALL_PATH" ]] && codesign -dvv "$INSTALL_PATH" 2>&1 | grep -q "Signature=adhoc"; then
  PREV_WAS_ADHOC=1
fi

# Quit any running Tonus process cleanly before replacing the bundle
if pgrep -x Tonus >/dev/null 2>&1; then
  echo "==> Quitting running Tonus.app..."
  osascript -e 'tell application "Tonus" to quit' >/dev/null 2>&1 || true
  for _ in {1..15}; do
    if ! pgrep -x Tonus >/dev/null 2>&1; then
      break
    fi
    sleep 0.2
  done
  if pgrep -x Tonus >/dev/null 2>&1; then
    pkill -x Tonus || true
    sleep 0.5
  fi
fi

echo "==> Installing $BUILT_APP -> $INSTALL_PATH"
rm -rf "$INSTALL_PATH"
ditto "$BUILT_APP" "$INSTALL_PATH"
codesign --verify --deep --strict --verbose=2 "$INSTALL_PATH"

if [[ "$RESET_TCC" -eq 1 || "$PREV_WAS_ADHOC" -eq 1 ]]; then
  echo "==> Resetting macOS TCC Microphone entry for com.lixiaolai.tonus"
  tccutil reset Microphone com.lixiaolai.tonus || true
fi

echo "==> Installed & verified:"
codesign -dvv "$INSTALL_PATH" 2>&1 | grep -E '^(Executable|Identifier|Authority|TeamIdentifier|Signature)'

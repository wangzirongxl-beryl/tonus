#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
if [ -z "${TONUS_XCF_LOCKED:-}" ] && command -v python3 >/dev/null 2>&1; then
    mkdir -p "$ROOT/core/target"
    exec env TONUS_XCF_LOCKED=1 python3 -c '
import fcntl, subprocess, sys
lock_path, script = sys.argv[1], sys.argv[2]
with open(lock_path, "w") as f:
    fcntl.flock(f.fileno(), fcntl.LOCK_EX)
    sys.exit(subprocess.call(["/bin/sh", script]))
' "$ROOT/core/target/.build_xcframework.lock" "$0"
fi
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"
if [ ! -x "$CARGO" ]; then CARGO=cargo; fi

MANIFEST="$ROOT/core/Cargo.toml"
OUT_DIR="$ROOT/bindings/swift/TonusCore/Artifacts"
HDR_DIR="$ROOT/bindings/include"
SPINA_HDR="$ROOT/core/include/spina_kernel.h"
TARGET_DIR="$ROOT/core/target"
export CARGO_TARGET_DIR="$TARGET_DIR"
MAC_LIB="$TARGET_DIR/aarch64-apple-darwin/release/libtonus_ffi.a"
IOS_LIB="$TARGET_DIR/aarch64-apple-ios/release/libtonus_ffi.a"
SIM_LIB="$TARGET_DIR/aarch64-apple-ios-sim/release/libtonus_ffi.a"
STAMP_FILE="$TARGET_DIR/.TonusCore.xcframework.sha256"
XCF_PATH="$OUT_DIR/TonusCore.xcframework"

MOD_DIR=$(mktemp -d "${TMPDIR:-/tmp}/tonus_xcf_mod.XXXXXX")
STAGE_DIR=""
trap 'rm -rf "$MOD_DIR"; if [ -n "$STAGE_DIR" ] && [ -f "$XCF_PATH/Info.plist" ]; then rm -rf "$STAGE_DIR"; fi' EXIT

# Generate modulemap so Swift imports CTonusCore cleanly from headers
cat > "$MOD_DIR/module.modulemap" <<'EOF'
module CTonusCore {
    header "tonus.h"
    header "spina_kernel.h"
    export *
}
EOF
cp "$HDR_DIR/tonus.h" "$MOD_DIR/tonus.h"
cp "$SPINA_HDR" "$MOD_DIR/spina_kernel.h"

echo "[1/4] Building libtonus_ffi.a for macOS arm64 (aarch64-apple-darwin)..."
"$CARGO" build --release --offline --locked --manifest-path "$MANIFEST" -p tonus-ffi --target aarch64-apple-darwin

echo "[2/4] Building libtonus_ffi.a for iOS arm64 (aarch64-apple-ios)..."
"$CARGO" build --release --offline --locked --manifest-path "$MANIFEST" -p tonus-ffi --target aarch64-apple-ios

echo "[3/4] Building libtonus_ffi.a for iOS Simulator arm64 (aarch64-apple-ios-sim)..."
"$CARGO" build --release --offline --locked --manifest-path "$MANIFEST" -p tonus-ffi --target aarch64-apple-ios-sim

mkdir -p "$OUT_DIR"
INPUT_HASH=$(shasum -a 256 "$HDR_DIR/tonus.h" "$SPINA_HDR" "$MAC_LIB" "$IOS_LIB" "$SIM_LIB" | shasum -a 256 | awk '{print $1}')
if [ "${TONUS_FORCE_XCF:-0}" != "1" ] && [ -f "$XCF_PATH/Info.plist" ] && [ -f "$STAMP_FILE" ] && [ "$(cat "$STAMP_FILE")" = "$INPUT_HASH" ]; then
    echo "OK (up-to-date): $XCF_PATH"
    exit 0
fi

echo "[4/4] Assembling TonusCore.xcframework..."
STAGE_DIR=$(mktemp -d "$OUT_DIR/.xcf_stage.XXXXXX")
xcodebuild -create-xcframework \
  -library "$MAC_LIB" -headers "$MOD_DIR" \
  -library "$IOS_LIB" -headers "$MOD_DIR" \
  -library "$SIM_LIB" -headers "$MOD_DIR" \
  -output "$STAGE_DIR/TonusCore.xcframework"

# True single-syscall atomic directory swap on macOS via renamex_np(RENAME_SWAP),
# so concurrent Swift/Xcode readers never observe a missing TonusCore.xcframework.
if [ -d "$XCF_PATH" ]; then
    python3 -c '
import ctypes, os, sys
new_path, cur_path = os.fsencode(sys.argv[1]), os.fsencode(sys.argv[2])
libc = ctypes.CDLL(None, use_errno=True)
RENAME_SWAP = 0x00000002
if hasattr(libc, "renamex_np"):
    rc = libc.renamex_np(new_path, cur_path, ctypes.c_uint(RENAME_SWAP))
    if rc != 0:
        err = ctypes.get_errno()
        raise OSError(err, os.strerror(err))
else:
    backup = cur_path + b".bak." + str(os.getpid()).encode()
    os.rename(cur_path, backup)
    try:
        os.rename(new_path, cur_path)
    except Exception:
        os.rename(backup, cur_path)
        raise
' "$STAGE_DIR/TonusCore.xcframework" "$XCF_PATH"
else
    mv "$STAGE_DIR/TonusCore.xcframework" "$XCF_PATH"
fi
printf '%s\n' "$INPUT_HASH" > "$STAMP_FILE"

echo "OK: $XCF_PATH"

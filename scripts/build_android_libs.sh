#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ANDROID_SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
NDK_DIR="${ANDROID_NDK_HOME:-}"
if [ -z "$NDK_DIR" ] && [ -d "$ANDROID_SDK/ndk" ]; then
    NDK_DIR="$(find "$ANDROID_SDK/ndk" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1 || true)"
fi
if [ -z "$NDK_DIR" ] || [ ! -d "$NDK_DIR" ]; then
    echo "ERROR: Android NDK not found under $ANDROID_SDK/ndk" >&2
    exit 1
fi

HOST_OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
if [ "$HOST_OS" = "darwin" ]; then
    HOST_TAG="darwin-x86_64"
else
    HOST_TAG="linux-x86_64"
fi
LLVM_BIN="$NDK_DIR/toolchains/llvm/prebuilt/$HOST_TAG/bin"
if [ ! -d "$LLVM_BIN" ]; then
    echo "ERROR: NDK LLVM bin not found at $LLVM_BIN" >&2
    exit 1
fi

CARGO="$HOME/.cargo/bin/cargo"
if [ ! -x "$CARGO" ]; then
    CARGO="$(command -v cargo || true)"
fi
if [ -z "$CARGO" ] || [ ! -x "$CARGO" ]; then
    echo "ERROR: cargo binary not found" >&2
    exit 1
fi

RUSTUP="$HOME/.cargo/bin/rustup"
if [ ! -x "$RUSTUP" ]; then
    RUSTUP="$(command -v rustup || true)"
fi
if [ -n "$RUSTUP" ] && [ -x "$RUSTUP" ]; then
    INSTALLED="$("$RUSTUP" target list --installed)"
    for triple in aarch64-linux-android x86_64-linux-android; do
        if ! printf '%s\n' "$INSTALLED" | grep -qx "$triple"; then
            echo "ERROR: rustup target '$triple' is not installed (run: rustup target add $triple)" >&2
            exit 1
        fi
    done
fi

API="${TONUS_ANDROID_API:-28}"
CARGO_TARGET_OUT="${CARGO_TARGET_DIR:-$REPO_ROOT/core/target}"
OUT_ROOT="$REPO_ROOT/android/audio-oboe/prebuilt"
mkdir -p "$OUT_ROOT/arm64-v8a" "$OUT_ROOT/x86_64"

echo "Building libtonus_ffi.a (arm64-v8a) via NDK $(basename "$NDK_DIR"), API $API..."
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$LLVM_BIN/aarch64-linux-android${API}-clang" \
CC_aarch64_linux_android="$LLVM_BIN/aarch64-linux-android${API}-clang" \
AR_aarch64_linux_android="$LLVM_BIN/llvm-ar" \
"$CARGO" build --release --offline --locked \
    --manifest-path "$REPO_ROOT/core/Cargo.toml" \
    --target-dir "$CARGO_TARGET_OUT" \
    -p tonus-ffi --target aarch64-linux-android

echo "Building libtonus_ffi.a (x86_64) via NDK $(basename "$NDK_DIR"), API $API..."
CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$LLVM_BIN/x86_64-linux-android${API}-clang" \
CC_x86_64_linux_android="$LLVM_BIN/x86_64-linux-android${API}-clang" \
AR_x86_64_linux_android="$LLVM_BIN/llvm-ar" \
"$CARGO" build --release --offline --locked \
    --manifest-path "$REPO_ROOT/core/Cargo.toml" \
    --target-dir "$CARGO_TARGET_OUT" \
    -p tonus-ffi --target x86_64-linux-android

cp "$CARGO_TARGET_OUT/aarch64-linux-android/release/libtonus_ffi.a" "$OUT_ROOT/arm64-v8a/libtonus_ffi.a"
cp "$CARGO_TARGET_OUT/x86_64-linux-android/release/libtonus_ffi.a" "$OUT_ROOT/x86_64/libtonus_ffi.a"
ls -lh "$OUT_ROOT/arm64-v8a/libtonus_ffi.a" "$OUT_ROOT/x86_64/libtonus_ffi.a"

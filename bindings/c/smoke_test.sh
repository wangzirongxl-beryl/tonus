#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cargo build --release --offline --locked --manifest-path "$ROOT/core/Cargo.toml" -p tonus-ffi
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/core/target}"
TMP_BIN=$(mktemp "${TMPDIR:-/tmp}/tonus_c_smoke.XXXXXX")
trap 'rm -f "$TMP_BIN"' EXIT
EXTRA_LIBS="-lm -lpthread -ldl"
cc -std=c17 -Wall -Wextra -Werror -DNDEBUG -I"$ROOT/bindings/include" \
  "$ROOT/bindings/c/smoke_test.c" \
  "$TARGET_DIR/release/libtonus_ffi.a" \
  $EXTRA_LIBS -o "$TMP_BIN"
"$TMP_BIN"

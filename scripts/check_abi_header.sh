#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
HDR="$ROOT/bindings/include/tonus.h"
FFI="$ROOT/core/tonus-ffi/src/lib.rs"

# 1. Strict C17 and C++17 syntax validation
if command -v clang >/dev/null 2>&1; then
  clang -fsyntax-only -std=c17 -Wall -Wextra -Werror -x c "$HDR"
  clang++ -fsyntax-only -std=c++17 -Wall -Wextra -Werror -x c++ "$HDR"
else
  gcc -fsyntax-only -std=c17 -Wall -Wextra -Werror -x c "$HDR"
fi

# 2. Symbol-surface and struct-field parity check between tonus.h and tonus-ffi/src/lib.rs
python3 - "$HDR" "$FFI" <<'PY'
import re, sys, pathlib
hdr = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
ffi = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8")
h_syms = set(re.findall(r"\b(tonus_[a-z0-9_]+)\s*\(", hdr))
f_syms = set(re.findall(r'pub\s+(?:unsafe\s+)?extern\s+"C"\s+fn\s+(tonus_[a-z0-9_]+)\s*\(', ffi))
missing_in_rust = sorted(h_syms - f_syms)
extra_in_rust = sorted(f_syms - h_syms)
if missing_in_rust or extra_in_rust:
    print(f"ABI drift detected: missing_in_rust={missing_in_rust} extra_in_rust={extra_in_rust}", file=sys.stderr)
    sys.exit(1)
# Check shared repr(C) struct field names match in order
structs = [
    "TonusEngineConfig", "TonusRuntimeConfig", "TonusTunerFrame",
    "TonusMetroConfig", "TonusSpellContext", "TonusChordQuery", "TonusChordVoicing",
    "TonusLibraryChord", "TonusPatternInfo", "TonusTrainerChordSlot",
    "TonusTrainerConfig", "TonusTrainerFrame", "TonusCapoEstimate",
]
for st in structs:
    hm = re.search(rf"typedef\s+struct\s+{st}\s*\{{(.*?)\}}\s*{st};", hdr, re.S)
    fm = re.search(rf"pub\s+struct\s+{st}\s*\{{(.*?)\}}", ffi, re.S)
    assert hm and fm, f"missing struct {st}"
    h_fields = re.findall(r"\b([a-z_][a-z0-9_]*)(?:\s*\[[^\]]*\])?\s*;", hm.group(1))
    f_fields = re.findall(r"pub\s+([a-z_][a-z0-9_]*)\s*:", fm.group(1))
    if h_fields != f_fields:
        print(f"ABI struct drift in {st}: header={h_fields} rust={f_fields}", file=sys.stderr)
        sys.exit(1)
print(f"ABI header check OK ({len(h_syms)} symbols, {len(structs)} structs matched)")
PY

# 3. Full cbindgen regeneration diff check when cbindgen is installed
if command -v cbindgen >/dev/null 2>&1; then
  TMP_HDR=$(mktemp "${TMPDIR:-/tmp}/tonus_cbindgen.XXXXXX.h")
  trap 'rm -f "$TMP_HDR"' EXIT
  cbindgen --config "$ROOT/core/tonus-ffi/cbindgen.toml" --crate tonus-ffi --output "$TMP_HDR" "$ROOT/core/tonus-ffi"
  diff -u "$HDR" "$TMP_HDR"
  echo "cbindgen drift check OK"
fi

#!/usr/bin/env python3
"""Self-contained Apple UI token & RT-safety static check (zero external host paths)."""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent / "apple" / "Shared"
if not ROOT.is_dir():
    print(f"ERROR: missing {ROOT}", file=sys.stderr)
    sys.exit(2)

errors = []
hex_re = re.compile(r"Color\(\s*(red:|#\w|\")")
for path in sorted(ROOT.rglob("*.swift")):
    rel = path.relative_to(ROOT.parent.parent)
    text = path.read_text(encoding="utf-8")
    in_ds = "DesignSystem" in path.parts
    for lineno, line in enumerate(text.splitlines(), 1):
        stripped = line.strip()
        if stripped.startswith("//"):
            continue
        if not in_ds and hex_re.search(line):
            errors.append(f"{rel}:{lineno}: raw Color literal outside DesignSystem/: {stripped}")
        if "os_unfair_lock_lock(&" in line or "os_unfair_lock_trylock(&" in line:
            errors.append(f"{rel}:{lineno}: inout & on os_unfair_lock_s is UB; use heap pointer")

if errors:
    for e in errors:
        print(e, file=sys.stderr)
    sys.exit(1)

swift_count = len(list(ROOT.rglob("*.swift")))
print(f"OK: 0 errors across {swift_count} Swift file(s) in apple/Shared")

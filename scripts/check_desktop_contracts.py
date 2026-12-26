#!/usr/bin/env python3
"""Portable static contract & ABI-parity check for Tonus desktop & web targets."""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)
    raise SystemExit(1)


def main() -> int:
    # 1. Web: real AudioWorkletProcessor, zero ScriptProcessorNode, icons present
    worklet = (ROOT / "web/worklet/tonus-audio-processor.js").read_text(encoding="utf-8")
    if "extends AudioWorkletProcessor" not in worklet:
        fail("web/worklet/tonus-audio-processor.js must extend AudioWorkletProcessor")
    for p in (ROOT / "web").rglob("*"):
        if p.is_file() and p.suffix in {".js", ".ts", ".html", ".css"} and "dist" not in p.parts:
            text = re.sub(r"/\*.*?\*/", "", p.read_text(encoding="utf-8"), flags=re.DOTALL)
            text = re.sub(r"//.*", "", text)
            if "createScriptProcessor" in text or "ScriptProcessorNode" in text:
                fail(f"Forbidden ScriptProcessorNode found in {p.relative_to(ROOT)}")
    if not (ROOT / "web/public/icons/favicon.svg").exists():
        fail("Missing compiled web icon web/public/icons/favicon.svg")

    # 2. Linux: GTK4/Libadwaita/PipeWire scaffold & hicolor icon present
    pw_c = (ROOT / "linux/src/pipewire_rt.c").read_text(encoding="utf-8")
    if "pw_stream_new_simple" not in pw_c or "PW_STREAM_FLAG_RT_PROCESS" not in pw_c:
        fail("linux/src/pipewire_rt.c must configure a PipeWire RT capture stream")
    if not (ROOT / "linux/data/com.lixiaolai.tonus.desktop").exists():
        fail("Missing linux/data/com.lixiaolai.tonus.desktop")
    if not any((ROOT / "linux/data/icons/hicolor").rglob("*.png")):
        fail("Missing compiled Linux hicolor PNG icons")

    # 3. Windows: ThemeDictionaries cover Light, Default/Dark, HighContrast + ABI parity with tonus.h
    app_xaml = (ROOT / "windows/Tonus.App/App.xaml").read_text(encoding="utf-8")
    for key in ('x:Key="Default"', 'x:Key="Light"', 'x:Key="HighContrast"'):
        if key not in app_xaml:
            fail(f"windows/Tonus.App/App.xaml missing ThemeDictionary {key}")
    wasapi = (ROOT / "windows/Tonus.AudioWasapi/wasapi_engine.cpp").read_text(encoding="utf-8")
    if '#include "tonus.h"' not in wasapi or "tonus_engine_process_block" not in wasapi:
        fail("windows/Tonus.AudioWasapi/wasapi_engine.cpp must call tonus_engine_process_block from tonus.h")
    if not (ROOT / "windows/Tonus.App/Assets/app.ico").exists():
        fail("Missing compiled Windows icon windows/Tonus.App/Assets/app.ico")

    header = (ROOT / "bindings/include/tonus.h").read_text(encoding="utf-8")
    cs = (ROOT / "bindings/dotnet/Tonus.Core/TonusNative.cs").read_text(encoding="utf-8")
    c_fns = set(re.findall(r"\b(tonus_[a-z0-9_]+)\s*\(", header))
    cs_fns = set(re.findall(r'EntryPoint\s*=\s*"(tonus_[a-z0-9_]+)"', cs))
    missing = sorted(c_fns - cs_fns)
    if missing:
        fail(f"bindings/dotnet/Tonus.Core/TonusNative.cs missing C-ABI entry points: {missing}")

    # 4. Hygiene: no hardcoded developer home paths
    for rel in ("web", "linux", "windows", "bindings/dotnet", "core/tonus-wasm"):
        base = ROOT / rel
        if not base.exists():
            continue
        for p in base.rglob("*"):
            if not p.is_file() or any(d in p.parts for d in ("target", "dist", "bin", "obj", "public")):
                continue
            if p.suffix not in {".rs", ".c", ".cpp", ".h", ".cs", ".xaml", ".csproj", ".ts", ".js", ".html", ".css", ".toml", ".json", ".desktop"}:
                continue
            txt = p.read_text(encoding="utf-8", errors="ignore")
            if "/Users/" in txt:
                fail(f"Hardcoded workstation path found in {p.relative_to(ROOT)}")

    print(f"OK: desktop & web contracts verified ({len(cs_fns)} C-ABI entry points matched).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Pack CC0 1.0 Meta Open Sound steel & nylon guitar zones into compact `.tnbank` banks.

Reads verified source OGGs from `facebookincubator/Meta-open-sound` (pass --src-root),
trims leading silence (preserving 2 ms pre-roll), caps to 2.5 s with 100 ms cosine fade-out,
normalizes peak conservatively for clean Vorbis encoding, re-encodes mono Ogg Vorbis (~52-56 kbps),
runs `tonus-cli detect-hz` (real `tonus-dsp` NSDF pitch detector) over the 120-600 ms steady tail
of each decoded zone to tag exact `detected_root_hz`, writes `steel_guitar.tnbank` and
`nylon_guitar.tnbank`, and generates `assets/audio/THIRD_PARTY_ASSETS.md`.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import pathlib
import struct
import subprocess
import sys
import tempfile
import wave
import zlib

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT_DIR = REPO_ROOT / "assets" / "audio"
TONUS_CLI = REPO_ROOT / "core" / "target" / "release" / "tonus-cli"

SAMPLE_RATE = 48_000
MAX_DURATION_SEC = 2.5
MAX_FRAMES = int(SAMPLE_RATE * MAX_DURATION_SEC)
PRE_ROLL_FRAMES = int(SAMPLE_RATE * 0.002)  # 2 ms attack pre-roll
FADE_OUT_FRAMES = int(SAMPLE_RATE * 0.100)  # 100 ms cosine tail fade
ONSET_THRESH = 0.0025  # ~-52 dBFS

# 18 sparse zones covering ALL 6 standard open strings (40,45,50,55,59,64) + E5 (76) natively (0 st shift),
# and every single chromatic note E2..E5 (40..76) within strictly <= ±1 semitone pitch shift!
ZONES: list[tuple[int, str, str]] = [
    (40, "StringLowE", "E2"),
    (42, "StringLowE", "Fs2"),
    (44, "StringLowE", "Gs2"),
    (45, "StringA", "A2"),
    (47, "StringA", "B2"),
    (49, "StringA", "Cs3"),
    (50, "StringD", "D3"),
    (52, "StringD", "E3"),
    (54, "StringD", "Fs3"),
    (55, "StringG", "G3"),
    (57, "StringG", "A3"),
    (59, "StringB", "B3"),
    (61, "StringB", "Cs4"),
    (64, "StringHighE", "E4"),
    (67, "StringHighE", "G4"),
    (70, "StringHighE", "As4"),
    (73, "StringHighE", "Cs5"),
    (76, "StringHighE", "E5"),
]

BANKS = [
    {
        "id": "meta-steel-guitar",
        "prefix": "INSGuitarSteel",
        "material": 0,
        "out_name": "steel_guitar.tnbank",
        "layers": [
            (0, "Vel01", 0, 75, 0.56, 8.0),   # soft / warm
            (1, "Vel03", 76, 127, 0.78, 6.0), # strong / bright
        ],
    },
    {
        "id": "meta-nylon-guitar",
        "prefix": "INSGuitarNylon",
        "material": 1,
        "out_name": "nylon_guitar.tnbank",
        "layers": [
            (0, "Vel01Finger", 0, 75, 0.56, 8.0),  # fingerstyle
            (1, "Vel03Pick", 76, 127, 0.78, 6.0),  # picked
        ],
    },
]


def midi_to_et_hz(midi: int) -> float:
    return 440.0 * (2.0 ** ((midi - 69) / 12.0))


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def decode_f32_mono(src_path: pathlib.Path) -> list[float]:
    proc = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(src_path), "-f", "f32le", "-ac", "1", "-ar", str(SAMPLE_RATE), "-"],
        capture_output=True,
        check=True,
    )
    n = len(proc.stdout) // 4
    return list(struct.unpack(f"<{n}f", proc.stdout))


def trim_and_prepare(samples: list[float], target_peak: float, max_boost: float) -> list[float]:
    # Find attack onset above ONSET_THRESH; preserve 2 ms pre-roll.
    onset = 0
    for i, s in enumerate(samples):
        if abs(s) >= ONSET_THRESH:
            onset = max(0, i - PRE_ROLL_FRAMES)
            break
    trimmed = samples[onset : onset + MAX_FRAMES]
    if len(trimmed) < 1024:
        raise RuntimeError(f"sample unexpectedly short after trim: {len(trimmed)}")

    # DC removal over trimmed clip.
    mean = sum(trimmed) / len(trimmed)
    trimmed = [s - mean for s in trimmed]

    # Peak normalization capped to avoid lifting noise floor on quiet upper-string finger plucks.
    peak = max(abs(s) for s in trimmed)
    if peak > 1e-6:
        gain = min(target_peak / peak, max_boost)
        trimmed = [max(-0.98, min(0.98, s * gain)) for s in trimmed]

    # Short 1 ms micro fade-in if onset was trimmed mid-wave + 100 ms cosine tail fade-out.
    fade_in = min(48, len(trimmed) // 4)
    for i in range(fade_in):
        trimmed[i] *= 0.5 * (1.0 - math.cos(math.pi * i / fade_in))

    fade_out = min(FADE_OUT_FRAMES, len(trimmed) // 3)
    tail_start = len(trimmed) - fade_out
    for i in range(fade_out):
        trimmed[tail_start + i] *= 0.5 * (1.0 + math.cos(math.pi * i / fade_out))

    return trimmed


def write_pcm16_wav(samples: list[float], wav_path: pathlib.Path) -> None:
    pcm = struct.pack(
        f"<{len(samples)}h",
        *(max(-32768, min(32767, int(round(s * 32767.0)))) for s in samples),
    )
    with wave.open(str(wav_path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(SAMPLE_RATE)
        wf.writeframes(pcm)


def encode_ogg_vorbis(wav_path: pathlib.Path, ogg_path: pathlib.Path, bitrate_kbps: int) -> None:
    subprocess.run(
        [
            "oggenc", "-Q",
            "-b", str(bitrate_kbps),
            "--advanced-encode-option", "lowpass_frequency=16",
            "-o", str(ogg_path),
            str(wav_path),
        ],
        check=True,
    )


def detect_root_hz(wav_path: pathlib.Path, expected_hz: float) -> tuple[float, float, int]:
    proc = subprocess.run(
        [str(TONUS_CLI), "detect-hz", str(wav_path), f"{expected_hz:.6f}"],
        capture_output=True,
        text=True,
        check=True,
    )
    data = json.loads(proc.stdout.strip())
    return float(data["detected_hz"]), float(data["clarity"]), int(data["samples"])


def verify_source_sha256sums(inst_dir: pathlib.Path) -> int:
    sums_path = inst_dir / "SHA256SUMS"
    checked = 0
    for line in sums_path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        expected_hash, rel = line.split(None, 1)
        rel = rel.lstrip("*")
        fpath = inst_dir / rel
        if not fpath.exists():
            raise RuntimeError(f"Missing source file listed in SHA256SUMS: {fpath}")
        actual = sha256_file(fpath)
        if actual != expected_hash:
            raise RuntimeError(f"SHA256 mismatch for {fpath}: expected {expected_hash} got {actual}")
        checked += 1
    return checked


def pack_bank(src_root: pathlib.Path, bank: dict, bitrate_kbps: int, tmp_dir: pathlib.Path) -> dict:
    inst_dir = src_root / "systems" / "instruments" / bank["id"]
    ogg_dir = inst_dir / "ogg"
    verified_count = verify_source_sha256sums(inst_dir)

    zone_records: list[dict] = []
    zone_table_bytes = bytearray()
    payload_bytes = bytearray()

    for midi, sname, note in ZONES:
        expected_hz = midi_to_et_hz(midi)
        for vel_layer, vel_tag, vel_min, vel_max, target_peak, max_boost in bank["layers"]:
            src_name = f"{bank['prefix']}_{sname}_{vel_tag}_{note}_01.ogg"
            src_file = ogg_dir / src_name
            if not src_file.exists():
                raise RuntimeError(f"Missing zone sample: {src_file}")

            src_sha = sha256_file(src_file)
            samples = decode_f32_mono(src_file)
            prepared = trim_and_prepare(samples, target_peak, max_boost)
            expected_frames = len(prepared)

            prep_wav = tmp_dir / f"{bank['material']}_{midi}_{vel_layer}_prep.wav"
            enc_ogg = tmp_dir / f"{bank['material']}_{midi}_{vel_layer}.ogg"
            dec_wav = tmp_dir / f"{bank['material']}_{midi}_{vel_layer}_dec.wav"

            write_pcm16_wav(prepared, prep_wav)
            encode_ogg_vorbis(prep_wav, enc_ogg, bitrate_kbps)

            # Decode the encoded Vorbis back to WAV and measure root pitch on the exact audio shipped!
            dec_samples = decode_f32_mono(enc_ogg)[:expected_frames]
            write_pcm16_wav(dec_samples, dec_wav)
            detected_hz, clarity, n_meas = detect_root_hz(dec_wav, expected_hz)
            cents_off = 1200.0 * math.log2(detected_hz / expected_hz)
            if abs(cents_off) > 40.0 or n_meas == 0:
                print(
                    f"WARN: {src_name} detected {detected_hz:.3f} Hz ({cents_off:+.2f}c, clarity={clarity:.3f}, n={n_meas}) — verify!",
                    file=sys.stderr,
                )

            ogg_bytes = enc_ogg.read_bytes()
            offset = len(payload_bytes)
            payload_bytes.extend(ogg_bytes)

            # Zone entry (24 bytes LE)
            zone_table_bytes.extend(
                struct.pack(
                    "<BBBBffIII",
                    midi,
                    vel_layer,
                    vel_min,
                    vel_max,
                    float(detected_hz),
                    1.0,  # peak_norm_gain (pre-normalized cleanly before Vorbis)
                    offset,
                    len(ogg_bytes),
                    expected_frames,
                )
            )
            zone_records.append(
                {
                    "src_name": src_name,
                    "src_sha256": src_sha,
                    "midi": midi,
                    "note": note,
                    "vel_layer": vel_layer,
                    "vel_tag": vel_tag,
                    "expected_hz": expected_hz,
                    "detected_hz": detected_hz,
                    "cents_off": cents_off,
                    "clarity": clarity,
                    "ogg_bytes": len(ogg_bytes),
                    "frames": expected_frames,
                }
            )

    crc = zlib.crc32(payload_bytes) & 0xFFFFFFFF
    header = struct.pack(
        "<8sHBBIHHIII",
        b"TNBANK01",
        1,                  # 8..10 version u16
        bank["material"],   # 10..11 material u8
        0,                  # 11..12 reserved u8
        SAMPLE_RATE,        # 12..16 sample_rate_hz u32
        len(zone_records),  # 16..18 zone_count u16
        0,                  # 18..20 reserved2 u16
        len(payload_bytes), # 20..24 total_payload_len u32
        crc,                # 24..28 payload_crc32 u32
        0,                  # 28..32 reserved3 u32
    )
    assert len(header) == 32, f"header must be 32 bytes, got {len(header)}"
    assert len(zone_table_bytes) == len(zone_records) * 24

    out_path = OUT_DIR / bank["out_name"]
    out_bytes = bytes(header) + bytes(zone_table_bytes) + bytes(payload_bytes)
    out_path.write_bytes(out_bytes)
    out_sha = sha256_file(out_path)
    print(
        f"OK: {out_path.name} — {len(zone_records)} zones, {len(out_bytes):,} bytes ({len(out_bytes)/1024:.1f} KiB), "
        f"crc32=0x{crc:08x}, sha256={out_sha[:16]}... (verified {verified_count} source SHA256SUMS)"
    )
    return {
        "bank": bank,
        "out_path": out_path,
        "out_bytes": len(out_bytes),
        "out_sha256": out_sha,
        "crc32": crc,
        "verified_source_files": verified_count,
        "zones": zone_records,
    }


def write_provenance(commit_sha: str, bitrate_kbps: int, results: list[dict]) -> None:
    lines: list[str] = [
        "# Third-Party Audio Assets Provenance",
        "",
        "Tonus bundles compact, commercially safe **CC0 1.0 Universal** real acoustic guitar sample banks",
        "packed into `.tnbank` (`TNBANK01`) mono Ogg Vorbis containers by `scripts/pack_guitar_banks.py`.",
        "",
        "## Upstream Source",
        "",
        "- **Repository:** `https://github.com/facebookincubator/Meta-open-sound`",
        f"- **Commit SHA:** `{commit_sha}`",
        "- **License:** **CC0 1.0 Universal (Public Domain Dedication)** — compatible with Tonus's `MIT OR Apache-2.0` license with no attribution obligation required (recorded here for full supply-chain provenance).",
        "- **Collections Used:**",
        "  - `systems/instruments/meta-steel-guitar` (18 zones × 2 layers: `Vel01`, `Vel03`, 48 kHz mono)",
        "  - `systems/instruments/meta-nylon-guitar` (18 zones × 2 layers: `Vel01Finger`, `Vel03Pick`, 48 kHz mono)",
        f"- **Packing Spec:** 18 sparse zones covering all 6 standard open strings natively + every chromatic note E2–E5 (`MIDI 40–76`) within `±1` semitone, `2.5 s` max sustain (`100 ms` cosine fade-out), `2 ms` attack pre-roll, mono Ogg Vorbis `{bitrate_kbps} kbps`, offline `tonus-dsp` NSDF pitch tagging (`120–600 ms` steady tail).",
        "",
        "## Generated Banks",
        "",
        "| File | Zones | Size (Bytes) | Size (KiB) | CRC-32 | SHA-256 | Source `SHA256SUMS` Verified |",
        "|---|---:|---:|---:|---|---|---:|",
    ]
    total_bytes = 0
    for r in results:
        total_bytes += r["out_bytes"]
        lines.append(
            f"| `assets/audio/{r['out_path'].name}` | {len(r['zones'])} | {r['out_bytes']:,} | {r['out_bytes']/1024:.1f} | `0x{r['crc32']:08x}` | `{r['out_sha256']}` | {r['verified_source_files']} / {r['verified_source_files']} OK |"
        )
    lines.append("")
    lines.append(f"**Combined Bank Footprint:** `{total_bytes:,}` bytes (`{total_bytes / (1024 * 1024):.2f} MiB`).")
    lines.append("")

    for r in results:
        lines.append(f"## Source Files — `{r['bank']['id']}` → `{r['out_path'].name}`")
        lines.append("")
        lines.append("| MIDI | Note | Layer | Source File | Source SHA-256 | Detected Hz | Offset (¢) | Clarity | Packed OGG Bytes |")
        lines.append("|---:|---|---|---|---|---:|---:|---:|---:|")
        for z in r["zones"]:
            lines.append(
                f"| {z['midi']} | {z['note']} | `{z['vel_tag']}` | `{z['src_name']}` | `{z['src_sha256']}` | {z['detected_hz']:.3f} | {z['cents_off']:+.2f} | {z['clarity']:.3f} | {z['ogg_bytes']:,} |"
            )
        lines.append("")

    prov_path = OUT_DIR / "THIRD_PARTY_ASSETS.md"
    prov_path.write_text("\n".join(lines), encoding="utf-8")
    print(f"OK: wrote {prov_path}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--src-root", required=True, help="Path to sparse clone of Meta-open-sound")
    parser.add_argument("--commit-sha", default="", help="Upstream commit SHA (auto-read via git if omitted)")
    parser.add_argument("--bitrate", type=int, default=48, help="Mono Ogg Vorbis target bitrate in kbps")
    args = parser.parse_args()

    src_root = pathlib.Path(args.src_root).resolve()
    if not TONUS_CLI.exists():
        raise SystemExit(f"Missing {TONUS_CLI}; build `cargo build --release -p tonus-cli` first.")

    commit_sha = args.commit_sha.strip()
    if not commit_sha:
        commit_sha = subprocess.check_output(["git", "-C", str(src_root), "rev-parse", "HEAD"], text=True).strip()

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="tonus_tnbank_") as tmp:
        tmp_dir = pathlib.Path(tmp)
        results = [pack_bank(src_root, bank, args.bitrate, tmp_dir) for bank in BANKS]
    write_provenance(commit_sha, args.bitrate, results)
    total = sum(r["out_bytes"] for r in results)
    print(f"TOTAL: {total:,} bytes ({total / (1024 * 1024):.2f} MiB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

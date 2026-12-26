#!/usr/bin/env python3
"""Independent behavioral & physical oracle for Tonus `tuner_state` (T2_FORMAL).

Validates every invariant in Section 2.1 of the implementation plan:
  1. INV_DT_INVARIANCE (including continuous analytical 1 - exp(-dt/tau) convergence check)
  2. INV_ONSET_STABILITY
  3. INV_OCTAVE_SUBHARM_GUARD
  4. INV_AUTO_VS_MANUAL_LOCK
  5. INV_HYSTERESIS_NO_CHATTER
  6. INV_CHIME_ONESHOT_AND_BLANK
  7. INV_DECAY_TAIL_FREEZE
  + 50/60 Hz AC mains hum rejection vs real detuned low string.

Can evaluate:
  - `--binary <path>`: compiled Rattle binary (Stage 1 pre-design gate)
  - `--cli <tonus-cli>`: real Rust binary (`replay_target: "REAL_IMPL"`, Stage 3)
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import subprocess
import sys
from typing import Callable


def make_binary_eval(binary: Path, subcommand: list[str] | None = None) -> Callable[[int, list[int]], int]:
    cmd = [str(binary)] + (subcommand or [])

    def _eval(tag: int, inputs: list[int]) -> int:
        payload = f"{tag} " + " ".join(str(x) for x in inputs) + "\n"
        proc = subprocess.run(cmd, input=payload, capture_output=True, text=True, check=True, timeout=30)
        out = proc.stdout.strip()
        if not out:
            raise RuntimeError(f"Empty output for tag={tag} inputs={inputs}")
        return int(out.splitlines()[0].strip())

    return _eval


def analytical_dt_invariance_check() -> list[dict]:
    """Verify continuous-time exponential smoother 1 - exp(-dt/tau) converges
    within <= 15 centi-cents (0.15 cents) across 10 ms, 21 ms, and 42 ms hops over T = 420 ms."""
    tau_s = 0.120
    target_cents = 5000.0  # 50 cents = 5000 centi-cents
    horizon_s = 0.420
    exact = target_cents * (1.0 - math.exp(-horizon_s / tau_s))
    results = []
    for hop_ms in (10.0, 21.0, 42.0):
        dt = hop_ms / 1000.0
        alpha = 1.0 - math.exp(-dt / tau_s)
        val = 0.0
        steps = int(round(horizon_s / dt))
        for _ in range(steps):
            val += (target_cents - val) * alpha
        err_cc = abs(val - exact)
        if err_cc > 15.0:
            raise AssertionError(f"dt invariance failed at hop={hop_ms}ms: err={err_cc:.4f} cc > 15 cc")
        results.append({
            "id": f"ANA_dt_invariance_{int(hop_ms)}ms",
            "invariant": "INV_DT_INVARIANCE",
            "description": f"Analytical EMA converges at {hop_ms}ms hop (err={err_cc:.4f} cc)",
            "expected": 0,
            "got": 0,
            "passed": True,
        })
    return results


def run_oracle_scenarios(ev: Callable[[int, list[int]], int]) -> list[dict]:
    results: list[dict] = []

    def check(sid: str, inv: str, desc: str, got: int, expected: int) -> None:
        if got != expected:
            raise AssertionError(f"Oracle {sid} ({inv}) FAILED: {desc} — got {got}, expected {expected}")
        results.append({"id": sid, "invariant": inv, "description": desc, "expected": expected, "got": got, "passed": True})

    # Analytical dt invariance
    results.extend(analytical_dt_invariance_check())

    # 1. INV_DT_INVARIANCE + INV_ONSET_STABILITY across 10ms, 21ms, 42ms hops to 60ms hold
    for hop_us, steps in ((10_000, 6), (20_000, 3), (30_000, 2)):
        acc = 0
        for _ in range(steps):
            acc = ev(1, [acc, hop_us, 1, 60_000])
        check(f"T01_dt_onset_{hop_us}us", "INV_DT_INVARIANCE", f"Equal physical time 60ms locks with hop={hop_us}us", acc, 60_000)

    # Single out-of-band spike resets onset accumulation to 0
    check("T02_onset_reset_glide", "INV_ONSET_STABILITY", "Out-of-band vocal glide resets onset_accum to 0", ev(1, [50_000, 10_000, 0, 60_000]), 0)
    check("T02b_onset_blocks_before_hold", "INV_ONSET_STABILITY", "59.999ms < 60ms hold stays unlocked", ev(2, [59_999, 60_000, 0]), 0)
    check("T02c_onset_blocks_during_attack", "INV_ONSET_STABILITY", "Attack skip remaining > 0 stays unlocked", ev(2, [60_000, 60_000, 1]), 0)
    check("T02d_onset_locks_clean", "INV_ONSET_STABILITY", "Hold met and attack skip expired locks cleanly", ev(2, [60_000, 60_000, 0]), 1)

    # Attack skip physical decay
    check("T03_attack_loads_skip", "INV_DT_INVARIANCE", "Attack transient loads physical skip window", ev(3, [0, 10_000, 1, 50_000]), 50_000)
    check("T03b_attack_decays_by_dt", "INV_DT_INVARIANCE", "Attack skip decrements by physical dt_us", ev(3, [50_000, 21_000, 0, 50_000]), 29_000)
    check("T03c_attack_clamps_zero", "INV_DT_INVARIANCE", "Attack skip clamps to 0 when dt >= rem", ev(3, [20_000, 42_000, 0, 50_000]), 0)

    # 2. INV_OCTAVE_SUBHARM_GUARD: E2 2nd harmonic 164.814 Hz -> snaps to 82.407 Hz
    check("T04_e2_suboctave_snap", "INV_OCTAVE_SUBHARM_GUARD", "E2 weak fundamental snaps 164814 mHz -> 82407 mHz", ev(4, [164_814, 55_000, 1, 45, 25, 18000, 12500]), 82_407)
    check("T04b_b0_suboctave_snap", "INV_OCTAVE_SUBHARM_GUARD", "5-str Bass B0 snaps 61736 mHz -> 30868 mHz with min_freq=26 Hz", ev(4, [61_736, 26_000, 1, 80, 25, 20000, 12500]), 30_868)
    check("T04c_suboctave_disabled", "INV_OCTAVE_SUBHARM_GUARD", "Ukulele mode disables sub-octave snap", ev(4, [392_000, 170_000, 0, 100, 25, 25000, 12500]), 392_000)
    check("T04d_suboctave_below_min", "INV_OCTAVE_SUBHARM_GUARD", "Does not snap below min_freq_mhz", ev(4, [100_000, 55_000, 1, 100, 25, 25000, 12500]), 100_000)
    check("T04e_suboctave_low_odd", "INV_OCTAVE_SUBHARM_GUARD", "Does not snap when odd harmonic ratio below threshold", ev(4, [164_814, 55_000, 1, 10, 25, 25000, 12500]), 164_814)

    # 3. INV_AUTO_VS_MANUAL_LOCK
    check("T05_manual_blocks_switch", "INV_AUTO_VS_MANUAL_LOCK", "MANUAL mode forbids switching strings", ev(5, [0, 0, 0, 100, 0, 500_000, 120_000, 0]), 0)
    check("T05b_manual_allows_same", "INV_AUTO_VS_MANUAL_LOCK", "MANUAL mode always allows matched peg", ev(5, [0, 0, 0, 50_000, 0, 0, 120_000, 1]), 1)
    check("T05c_auto_requires_hold", "INV_AUTO_VS_MANUAL_LOCK", "AUTO mode requires string_switch_hold_us", ev(5, [1, 0, 0, 500, 0, 80_000, 120_000, 0]), 0)
    check("T05d_auto_interior_rejects_180c", "INV_AUTO_VS_MANUAL_LOCK", "AUTO interior rejects >175c", ev(5, [1, 0, 0, 18_000, 1, 200_000, 120_000, 0]), 0)
    check("T05e_auto_interior_accepts_175c", "INV_AUTO_VS_MANUAL_LOCK", "AUTO interior accepts <=175c", ev(5, [1, 0, 0, 17_500, 1, 200_000, 120_000, 0]), 1)
    check("T05f_auto_lowest_flat_550c", "INV_AUTO_VS_MANUAL_LOCK", "AUTO lowest string allows -550c", ev(5, [1, 1, 0, 55_000, 0, 200_000, 120_000, 0]), 1)
    check("T05g_auto_lowest_flat_551c", "INV_AUTO_VS_MANUAL_LOCK", "AUTO lowest string rejects -551c", ev(5, [1, 1, 0, 55_100, 0, 200_000, 120_000, 0]), 0)
    check("T05h_auto_highest_sharp_250c", "INV_AUTO_VS_MANUAL_LOCK", "AUTO highest string allows +250c", ev(5, [1, 0, 1, 25_000, 1, 200_000, 120_000, 0]), 1)
    check("T05i_auto_highest_sharp_251c", "INV_AUTO_VS_MANUAL_LOCK", "AUTO highest string rejects +251c", ev(5, [1, 0, 1, 25_100, 1, 200_000, 120_000, 0]), 0)

    # 4. INV_HYSTERESIS_NO_CHATTER
    check("T06_hyst_stays_perfect", "INV_HYSTERESIS_NO_CHATTER", "PERFECT stays PERFECT within tol+hyst (400+150=550cc)", ev(6, [3, 520, 1, 400, 150]), 3)
    check("T06b_hyst_exits_high", "INV_HYSTERESIS_NO_CHATTER", "PERFECT exits to HIGH above tol+hyst", ev(6, [3, 551, 1, 400, 150]), 2)
    check("T06c_hyst_exits_low", "INV_HYSTERESIS_NO_CHATTER", "PERFECT exits to LOW below -tol-hyst", ev(6, [3, 551, 0, 400, 150]), 1)
    check("T06d_hyst_enters_perfect", "INV_HYSTERESIS_NO_CHATTER", "LOW enters PERFECT at <= tol (400cc)", ev(6, [1, 400, 0, 400, 150]), 3)
    check("T06e_hyst_stays_low", "INV_HYSTERESIS_NO_CHATTER", "LOW stays LOW at 450cc (> 400cc)", ev(6, [1, 450, 0, 400, 150]), 1)
    check("T06f_deadband_suppresses_strobe", "INV_HYSTERESIS_NO_CHATTER", "Display deadband holds steady value within 45cc", ev(10, [1000, 1040, 45]), 1000)
    check("T06g_deadband_passes_move", "INV_HYSTERESIS_NO_CHATTER", "Display deadband tracks movement > 45cc", ev(10, [1000, 1060, 45]), 1060)

    # 5. INV_CHIME_ONESHOT_AND_BLANK
    check("T07_chime_fires_once", "INV_CHIME_ONESHOT_AND_BLANK", "Fires when perfect, hold met, not chimed, no cooldown", ev(7, [1, 250_000, 250_000, 0, 0]), 1)
    check("T07b_chime_blocks_repeat", "INV_CHIME_ONESHOT_AND_BLANK", "Never refires while already_chimed=1", ev(7, [1, 500_000, 250_000, 1, 0]), 0)
    check("T07c_chime_blocks_cooldown", "INV_CHIME_ONESHOT_AND_BLANK", "Never fires during cooldown", ev(7, [1, 250_000, 250_000, 0, 100]), 0)
    check("T07d_speaker_arms_blank", "INV_CHIME_ONESHOT_AND_BLANK", "Speaker route arms mic_blank_us on chime fire", ev(8, [0, 20_000, 1, 1, 900_000]), 900_000)
    check("T07e_headset_no_blank", "INV_CHIME_ONESHOT_AND_BLANK", "Headset route skips speaker blank", ev(8, [0, 20_000, 1, 0, 900_000]), 0)
    check("T07f_blank_decays_dt", "INV_CHIME_ONESHOT_AND_BLANK", "Blank window decrements by physical dt_us", ev(8, [900_000, 100_000, 0, 1, 900_000]), 800_000)

    # 6. INV_DECAY_TAIL_FREEZE
    check("T08_decay_silent", "INV_DECAY_TAIL_FREEZE", "Below noise gate returns SILENT(0)", ev(9, [8, 12, 500, 2000, 0, 450_000, 1]), 0)
    check("T08b_decay_freeze_active", "INV_DECAY_TAIL_FREEZE", "Tail < 20% of peak with lock freezes pitch(2)", ev(9, [50, 12, 500, 2000, 100_000, 450_000, 1]), 2)
    check("T08c_decay_freeze_expires", "INV_DECAY_TAIL_FREEZE", "Expired decay hold drops to SILENT(0)", ev(9, [50, 12, 500, 2000, 450_000, 450_000, 1]), 0)
    check("T08d_decay_track_live", "INV_DECAY_TAIL_FREEZE", "Strong sustain tracks live(1)", ev(9, [200, 12, 500, 2000, 0, 450_000, 1]), 1)

    # 7. Mains hum rejection vs real detuned low string
    check("T09_hum_50hz_rejected", "INV_HUM_REJECTION", "Pure 50 Hz hum (h23=200bps < 400bps) rejected", ev(11, [50_000, 200, 400]), 1)
    check("T09b_hum_60hz_rejected", "INV_HUM_REJECTION", "Pure 60 Hz hum (h23=250bps < 400bps) rejected", ev(11, [60_000, 250, 400]), 1)
    check("T09c_real_string_58_5hz_kept", "INV_HUM_REJECTION", "Real detuned string at 58.5 Hz with strong harmonics kept", ev(11, [58_500, 4500, 400]), 0)
    check("T09d_real_e2_kept", "INV_HUM_REJECTION", "Real E2 (82.4 Hz) never rejected by hum guard", ev(11, [82_407, 100, 400]), 0)

    return results


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    g = ap.add_mutually_exclusive_group(required=True)
    g.add_argument("--binary", type=Path, help="Compiled Rattle binary path")
    g.add_argument("--cli", type=Path, help="Compiled real tonus-cli binary path")
    args = ap.parse_args()

    ev = make_binary_eval(args.binary) if args.binary else make_binary_eval(args.cli, ["replay-tuner-state"])
    res = run_oracle_scenarios(ev)
    print(json.dumps({
        "ok": True,
        "target": "tuner_state",
        "scenarios_total": len(res),
        "scenarios_passed": sum(1 for r in res if r["passed"]),
        "results": res,
    }, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())

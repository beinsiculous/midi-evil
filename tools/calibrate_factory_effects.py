#!/usr/bin/env python3
"""Compare selected factory sounds with user-owned NanoStudio references.

Render the built-in presets first:
    cargo run -p evil-synth --example phase6_render -- \
      --preset fm-zapper --output-dir target/factory-effects/native/fm-zapper \
      --cases c2,c3,c4,c5
    cargo run -p evil-synth --example phase6_render -- \
      --preset falling-down --output-dir target/factory-effects/native/falling-down \
      --cases c2,c3,c4,c5
    cargo run -p evil-synth --example phase6_render -- \
      --preset congregation --output-dir target/factory-effects/native/congregation \
      --cases c2,c3,c4,c5
    cargo run -p evil-synth --example phase6_render -- \
      --preset unoffensive --output-dir target/factory-effects/native/unoffensive \
      --cases c2,c3,c4,c5
    cargo run -p evil-synth --example phase6_render -- \
      --preset gremlins --output-dir target/factory-effects/native/gremlins \
      --cases c2,c3,c4,c5
    cargo run -p evil-synth --example phase6_render -- \
      --preset plucky-loop --output-dir target/factory-effects/native/plucky-loop \
      --cases c2,c3,c4,c5

Then write the reproducible report:
    python3 -I tools/calibrate_factory_effects.py

Only measurements and basenames enter the JSON; reference audio stays local.
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calibrate_phase6_audio import (
    common_method, compare, measure, parse_window as parse_window_value, rms, seconds_slice,
)

SCHEMA = "midi-evil-factory-effects-comparison-v1"
PITCH_HZ = {"c2": 65.406391, "c3": 130.812783, "c4": 261.625565, "c5": 523.251131}
PRESETS = ("fm-zapper", "falling-down", "congregation", "unoffensive", "gremlins", "plucky-loop")
SHORT_GATE_SECONDS = {"0p05": 26 / 512, "0p125": 64 / 512, "0p25": 128 / 512}


def parse_window(value: str) -> tuple[float, float]:
    try:
        return parse_window_value(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError(str(error)) from error


def parse_presets(value: str) -> tuple[str, ...]:
    presets = tuple(value.split(","))
    if not value or any(preset not in PRESETS for preset in presets) or len(set(presets)) != len(presets):
        raise argparse.ArgumentTypeError(f"choose unique comma-separated presets from {', '.join(PRESETS)}")
    return presets


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--reference-dir", type=Path, default=Path("target/factory-effects/references"))
    parser.add_argument("--native-root", type=Path, default=Path("target/factory-effects/native"))
    parser.add_argument("--output", type=Path, default=Path("target/factory-effects/comparison.json"))
    parser.add_argument("--presets", type=parse_presets, default=PRESETS, help="comma-separated subset of available presets")
    parser.add_argument("--sample-rate", type=int, default=48_000)
    parser.add_argument("--note-seconds", type=float, default=2.0)
    parser.add_argument("--release-tail", type=parse_window, default=parse_window("2:2.5"))
    parser.add_argument("--early-tail", type=parse_window, default=parse_window("3:4"))
    parser.add_argument("--late-tail", type=parse_window, default=parse_window("6:7"))
    args = parser.parse_args()
    if args.sample_rate < 48_000 or not math.isfinite(args.note_seconds) or args.note_seconds != 2.0:
        parser.error("use --sample-rate >= 48000 and the verified two-second note gate")
    args.tail_windows = {"release": args.release_tail, "early": args.early_tail, "late": args.late_tail}
    for name, window in args.tail_windows.items():
        if window[0] < args.note_seconds:
            parser.error(f"--{name.replace('_', '-')} must start at or after the note gate")
    return args


def main() -> int:
    args = parse_args()
    comparisons = []
    for slug in args.presets:
        for label, expected in PITCH_HZ.items():
            reference_path = args.reference_dir / f"{slug}-{label}.wav"
            native_path = args.native_root / slug / f"{label}.wav"
            reference, reference_audio = measure(
                reference_path, args.sample_rate, args.note_seconds, expected, args.tail_windows,
            )
            native, native_audio = measure(
                native_path, args.sample_rate, args.note_seconds, expected, args.tail_windows,
            )
            if slug in ("falling-down", "gremlins", "plucky-loop"):
                reference["tuning"] = None
                native["tuning"] = None
            comparison = compare(reference_audio, native_audio, args.sample_rate, args.note_seconds)
            comparisons.append({
                "preset": slug,
                "label": label,
                "reference": reference,
                "native": native,
                "comparison": comparison,
            })
            print(
                f"{slug:12s} {label}: RMS {native['held_note_rms']:.6f} / ref "
                f"{reference['held_note_rms']:.6f}; centroid "
                f"{native['held_note_spectrum']['spectral_centroid_hz']:.1f} / ref "
                f"{reference['held_note_spectrum']['spectral_centroid_hz']:.1f} Hz; tail corr "
                f"{comparison['full_tail_10ms_envelope_correlation']:.4f}"
            )
    short_gates = []
    short_gate_cases = SHORT_GATE_SECONDS.items() if "falling-down" in args.presets else ()
    for label, gate_seconds in short_gate_cases:
        reference_path = args.reference_dir / f"falling-down-c4-gate-{label}.wav"
        native_path = args.native_root / f"falling-down-gate-{label}.wav"
        if not reference_path.exists() or not native_path.exists():
            continue
        reference, reference_audio = measure(reference_path, args.sample_rate, gate_seconds, 261.625565, {})
        native, native_audio = measure(native_path, args.sample_rate, gate_seconds, 261.625565, {})
        for measurement, audio in ((reference, reference_audio), (native, native_audio)):
            measurement["tuning"] = None
            measurement["post_gate_rms"] = rms(seconds_slice(
                audio, args.sample_rate, gate_seconds, min(gate_seconds + 0.5, audio.size / args.sample_rate),
            ))
        comparison = compare(reference_audio, native_audio, args.sample_rate, gate_seconds)
        short_gates.append({
            "label": label,
            "gate_seconds": gate_seconds,
            "reference": reference,
            "native": native,
            "comparison": comparison,
        })
        print(
            f"falling-down gate {label}: held {native['held_note_rms']:.6f} / ref "
            f"{reference['held_note_rms']:.6f}; post-gate {native['post_gate_rms']:.6f} / ref "
            f"{reference['post_gate_rms']:.6f}"
        )
    report = {
        "schema": SCHEMA,
        "provenance": "Original synthesis compared with user-owned local NanoStudio 1.42 B51/B52/B53/B54/B55/B59 captures; no copied reference audio in public assets.",
        "method": common_method(args.sample_rate, args.note_seconds, args.tail_windows),
        "notes": "Falling Down uses noise oscillators; Gremlins has independently transposed oscillators and Plucky Loop has strong sub-octave content, so their single-fundamental pitch estimates are intentionally omitted.",
        "presets": args.presets,
        "comparisons": comparisons,
        "short_gates": short_gates,
    }
    encoded = json.dumps(report, indent=2, sort_keys=True, allow_nan=False) + "\n"
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(encoded, encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

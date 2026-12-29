# A17.Nasty reference comparison

Local compatibility research only. NanoStudio-derived banks and reference WAVs stay under `target/` and are not redistributed as MIDI Evil assets.

## Recalibration (2026-12-29)

The values below replace the calibration in the later sections, which stay as the record. Direct recordings with the sends and master effects off showed that the sync recipe was already right, random step, falling saw and rate switch included, and that the preset ran about 4 dB hotter than NanoStudio. Its output limiter then squashed it, which hid the real level and made velocity look non-linear.

| Setting | Before | Now |
| --- | --- | --- |
| Gain | 0.93 | 0.57 |
| Pitch gain per octave | 0.28 | 0.19 |
| Vibrato | 5 cents | 19.3 cents |
| Detune | 15.5 cents | 11 cents |
| Low-pass | 15.5 kHz | 18 kHz |
| Attack / decay / release | 3 / 350 / 15 ms | 2.1 / 290 / 24 ms |
| Delay mix | 0.50 | 0.49 |

Averaged over six random seeds and four pitches, the third-octave spectrum with its level kept is now 2.3 dB from NanoStudio's, against 3.1 dB before. The dotted-quarter cross delay is the preset's own insert and is unchanged.

## Fixture

- NanoStudio 1.42, Global A record 17 (`Nasty`), with the factory 636-byte preset record as the parameter source.
- One C4 note, velocity 110, at 120 BPM, held for one complete 4/4 bar (2 seconds; 1,920 ticks at 480 ticks/quarter or 1,024 at 256).
- **Entire Song** mixdown with **Render tail** enabled.
- Clean comparison: channel/master gain 1 and master compressor, EQ, reverb, and delay disabled so the render isolates A17 and its insert delay.
- Reference: `target/nasty/a17-wholebar-clean-nanostudio.wav`, stereo PCM16 at 44,100 Hz, 8.705 seconds, SHA-256 `7db8817fde630832c8b730d87d147842ff3ecaa3a4043deb30a89c0aba6b5359`.
- Current native: `target/nasty/refined-nasty/final-c4.wav`, stereo PCM16 at 48,000 Hz, SHA-256 `d85dca3ef2bd754262b683289a27522bb7ea3089ea8be70346e1469787eec83a`. `antigravity-nasty`, `melody-final`, `echo-final`, and `beatsync-*` are historical.
- Reproduce the native side with `docs/cli-ai.md`'s full-bar workflow, using gain 1 for both track and master. Resample before comparing numeric metrics.

## Refined square-sync calibration, measured on 2026-12-14

Restoring the bandlimited `Square` oscillator, `ratio: 1.25` hard sync (`-53 dB` nulls at harmonics 5, 10, 15 in `a17-strict-dry-nanostudio.wav`), `15.5 kHz` 24 dB/oct low-pass (`resonance: 0.02`, `key_tracking_ratio: 0.75`), `dc_block_hz: 7.5`, `sustain_level: 0.74`, `release_seconds: 0.015`, and calibrated LFO sync-ratio depths (`0.80 / 1.95` octaves) at `gain: 0.93` brings the matched melody closer to NanoStudio on level, centroid, stereo width, and envelope correlation without clipping (`peak: 0.8448`). Renders and reports are under `target/nasty/refined-nasty/`.

- Reference: `target/nasty/melody-comparison/a17-melody-nanostudio.wav`, stereo PCM16 at 44,100 Hz, 11.468 seconds, SHA-256 `21f6fc328ec772a105769881ff7f3dec0d1999c6fa42cda52a3e277248c17436`.
- Native: `target/nasty/refined-nasty/final-melody.wav`, stereo PCM16 at 48,000 Hz, SHA-256 `8610b353bb6418629241cf6695e2e4c495cbf596c8cc97bf04199dd5eb133ee1`.

| Metric | Native | NanoStudio |
| --- | ---: | ---: |
| Performance RMS, 0–4 s | 0.371829 | 0.375701 |
| Tail RMS, 4–12 s | 0.056536 | 0.051664 |
| Complete RMS | 0.219455 | 0.225771 |
| Performance 10 ms envelope correlation | 0.7517 | 1.0 |
| Complete 10 ms envelope correlation | 0.9506 | 1.0 |
| Post-performance 10 ms envelope correlation | 0.9720 | 1.0 |
| Complete stereo-side RMS | 0.068647 | 0.075519 |
| Active duration | 9.252 s | 8.915 s |

Full-tail 10 ms envelope correlations reach `0.9213 / 0.9387 / 0.9385 / 0.9457` across C2–C5 (`final-pitches.json`) and `0.9499 / 0.9658` at 60/240 BPM (`final-bpm60.json`, `final-bpm240.json`), with performance spectral centroid `3,411 Hz` versus `3,441 Hz`.

## Octave hard-sync, 4-LFO graph, and asymmetric cross-delay follow-up, measured on 2026-11-24

Replacing the linear sync-ratio and amplitude-saw approximation with the decoded A17 modulation graph and asymmetric cross-delay improves every matched-melody correlation, level, stereo-width, and per-note gate metric without clipping. Renders and reports are under `target/nasty/antigravity-nasty/`.

- Reference: `target/nasty/melody-comparison/a17-melody-nanostudio.wav`, stereo PCM16 at 44,100 Hz, 11.468 seconds, SHA-256 `21f6fc328ec772a105769881ff7f3dec0d1999c6fa42cda52a3e277248c17436`.
- Native: `target/nasty/antigravity-nasty/melody.wav`, stereo PCM16 at 48,000 Hz, 12.040 seconds, SHA-256 `b50b0feb8a3cfec902575e3d48146f531e91cbbd5540f964e75b275a3c35c31b`.

| Metric | Native | NanoStudio |
| --- | ---: | ---: |
| Performance RMS, 0–4 s | 0.357272 | 0.375701 |
| Tail RMS, 4–12 s | 0.054993 | 0.051664 |
| Complete RMS | 0.210751 | 0.225771 |
| Performance 10 ms envelope correlation | 0.7408 | 1.0 |
| Complete 10 ms envelope correlation | 0.9447 | 1.0 |
| Post-performance 10 ms envelope correlation | 0.9762 | 1.0 |
| Complete stereo-side RMS | 0.066967 | 0.075519 |
| Active duration | 9.252 s | 8.915 s |

Max Nasty now uses opt-in octave-scaled hard sync (`modulation_octaves: true`, `ratio: 1.25`) with per-voice DC blocking (`dc_block_hz: 15.0`) so collapsed sync (`ratio < 0.5`) gates naturally to silence without an amplitude LFO, while `Patch::uses_output_dc_block()` skips the redundant post-limiter output DC blocker so rendered and live peaks remain bounded in `[-1.0, 1.0]`. Modulation uses four LFOs: free-running 10.4 Hz sine pitch vibrato (`5.0` cents), beat-synced 1/16 random-step sync ratio (`0.8` oct), beat-synced 1/3-beat saw-down sync ratio (`2.0` oct), and a beat-synced 2-beat square `LfoRate` lane (`1/3` depth) switching the saw between 1/16 and 1/8 notes. The filter is a 24 dB/oct 14 kHz low-pass (`resonance: 0.017`, `key_tracking_ratio: 0.65`) at `gain: 0.9` and `pitch_gain_per_octave: 0.28`, feeding a 2:1 asymmetric `StereoCross` delay (`beats_per_cycle: 1.5`, capped at `0.75 s` left / `0.375 s` right via `right_time_ratio: 0.5`, `feedback: 0.5`, `mix: 0.5`, `tail_seconds: 8.0`).

Every melody gate sits within `-1.34 / +0.42 dB` of `a17-melody-nanostudio.wav` with zero clipped samples (peak `0.8509`), and mean per-note absolute log2 spectral-centroid error drops to `0.1128` oct. Full-tail 10 ms envelope correlations reach `0.9199 / 0.9340 / 0.9374 / 0.9432` across C2–C5 (`pitches.json`) and `0.9483 / 0.9630` at 60/240 BPM (`bpm60.json`, `bpm240.json`), with final-second resting DC mean `<= 3.1e-6`. Inspection of the NanoStudio project XML confirmed that `a17-melody.prj` renders clean (`Mixer Vol=1.0`, `Eden1 Vol=1.0`, `TCE-1` and `EQ-3B` disabled), whereas the older working single-note/tempo captures (`a17-c3-working.prj`, `a17-60-ui.prj`, `a17-240-ui.prj`) had lower mixer gains (`0.797937` / `0.896241`) and master `TCE-1`/`EQ-3B` enabled, explaining why held-note RMS (`0.3595 / 0.3655 / 0.3327 / 0.2878`) sits above those historical captures; C5 remains slightly brighter (`5,348` vs `4,357 Hz` in the melody) at 48 kHz vs 44.1 kHz.

## Matched-melody follow-up, measured on 2026-11-13

The held-note calibration hid structural behavior that only appears in a performance. A new two-bar fixture plays the same twelve syncopated C2–C5 notes with identical gates and velocities 96–120 in both engines, at 120 BPM with track/master gain 1, disabled master/send effects, and a rendered tail. The NanoStudio-saved project and comparison reports are under `target/nasty/melody-comparison/`; the built-in render is `target/nasty/melody-final/melody.wav`.

- Reference: `target/nasty/melody-comparison/a17-melody-nanostudio.wav`, stereo PCM16 at 44,100 Hz, 11.468 seconds, SHA-256 `21f6fc328ec772a105769881ff7f3dec0d1999c6fa42cda52a3e277248c17436`.
- Native: `target/nasty/melody-final/melody.wav`, stereo PCM16 at 48,000 Hz, 12.040 seconds, SHA-256 `a6c0771d25cf2d6fa5fc1ff330d7ae3de344c194ee2d80ce2230106fdc84306f`.

| Metric | Native | NanoStudio |
| --- | ---: | ---: |
| Performance RMS, 0–4 s | 0.341566 | 0.375701 |
| Complete RMS | 0.198950 | 0.225771 |
| Performance 10 ms envelope correlation | 0.6789 | 1.0 |
| Complete 10 ms envelope correlation | 0.9260 | 1.0 |
| Post-performance 10 ms envelope correlation | 0.9456 | 1.0 |
| Complete stereo-side RMS | 0.056752 | 0.075519 |
| Active duration | 9.181 s | 8.915 s |

The reference is exactly dual-mono until frame 16,665 at 44,100 Hz (0.377891 seconds), then becomes stereo. This is the approximately 2.891 ms source onset plus a **375 ms dotted-eighth delay**, not the previously inferred 500 ms mono-compatible delay. At 60/120/240 BPM the first stereo frame confirms a 0.75-beat delay capped at 0.375 seconds. The first isolated echo is right-channel-only, with 0.9977 waveform correlation to the dry note and 0.4985 fitted gain. `DelayMode::PingPong` models this centered-input alternating routing in shared offline, automated, typed-insert, and live paths; existing `StereoCross` behavior is unchanged.

The melody calibration sets gain 1.0, attack 3 ms, wet mix 0.5, feedback 0.65, an 8-second allocated tail, and `key_tracking_ratio: 0.5` on the 18 kHz low-pass filter. Every gate is now within +0.26/-2.01 dB of its matched reference, versus -6.94/-9.68 dB before this follow-up. Half-rate key tracking reduces mean per-note absolute log spectral-centroid error from 0.1211 to 0.0930 while slightly improving performance/complete correlation, RMS, stereo-side RMS, and C2's gate. Feedback 0.65 gives the best combined tail/duration result; 0.7 overextends it. Envelope-decay/sustain and sync-ratio-depth sweeps did not produce a better combined result, so they were not adopted. Reports and rejected-candidate measurements are under `target/nasty/melody-comparison/`.

The tracking change is not uniform: some G3/C4 gates become brighter, and complete-melody centroid rises from 3,865 to 3,984 Hz against the reference's 3,871 Hz. It improves the aggregate per-note spectral match rather than claiming a uniform spectrum match. The ratio defaults to 1.0 for legacy patches and other presets, with shared offline/live behavior and Patch Lab controls. Candidate renders and the tracking sweep are under `target/nasty/melody-tracking/`.

Additional trough experiments were rejected. Increasing effective amplitude-saw depth from 1.0 to 1.25–2.0 improved only the isolated first-note dry shape while worsening full-melody correlation, levels, stereo width, and gate error. Routing a second LFO4 lane into amplitude articulation at 0.1–0.5 rate depth gave at most small full-melody gains with worse isolated dry correlation, so it was not adopted. Those reports are under `target/nasty/melody-trough/`.

This is a better performance match, not a uniform improvement. Performance-window envelope correlation is only 0.6789, C2's gate remains 2.01 dB quiet, native peaks remain slightly lower, and dry trough/spectral shapes still differ. Older held-note RMS matches are **not preserved**: C2/C3/C4/C5 held RMS is 0.326296/0.321077/0.392097/0.335896 against 0.224185/0.179252/0.147276/0.129100. Their full-tail correlations remain 0.9088–0.9128. At 60/240 BPM, held RMS is 0.410598/0.294189 against 0.146528/0.166470, full-tail correlations are 0.9379/0.9435, and active durations are 9.628/3.631 seconds against 9.126/3.626. Current multi-pitch reports are `target/nasty/melody-final/pitches.json`, `60.json`, and `240.json`. The sections below retain the earlier held-note calibrations as history, not current level claims.

## Echo and audition follow-up, measured on 2026-11-13

A multi-pitch/tempo delay sweep changed wet mix from 0.25 to 0.27 and feedback from 0.56 to 0.555. This strengthens every early tail while retaining the late-tail calibration. Reports are `target/nasty/echo-final.json` and `target/nasty/echo-final-{60,240}.json`; built-in WAVs are in `target/nasty/echo-final/`. The modulation and Phase 6 sections below retain their historical baselines.

| Pitch | Early RMS before → after (reference) | Late RMS after (reference) | Active seconds before → after (reference) |
| --- | ---: | ---: | ---: |
| C2 | 0.022707 → 0.023893 (0.027439) | 0.000699 (0.000739) | 7.433 → 7.432 (7.253) |
| C3 | 0.018849 → 0.019833 (0.023048) | 0.000580 (0.000585) | 7.429 → 7.315 (7.254) |
| C4 | 0.015482 → 0.016291 (0.016845) | 0.000476 (0.000455) | 7.427 → 7.302 (7.254) |
| C5 | 0.012608 → 0.013267 (0.014082) | 0.000389 (0.000381) | 7.314 → 7.303 (7.253) |

At 60/240 BPM, early RMS improves from 0.005186/0.003945 to 0.005345/0.004074 against references 0.005598/0.004846. Full-tail envelope correlations remain close at 0.9028/0.9360, although held-note RMS and envelope correlation regress slightly. The 60 BPM held RMS is now 10.4% high and active duration is 237 ms long.

Sync-ratio/filter, pulse-width, resonance, and true sync-mix prototypes did not improve the combined sharpness/dry/wet measurements, so none was adopted. For listening beyond the held-note fixtures, `target/nasty/max-nasty-audition.evil` and `.wav` contain twelve syncopated notes across C2–C5 with velocity accents. This is an original audition pattern, not a NanoStudio reference comparison.

## Modulation follow-up, measured on 2026-11-13

A dry/no-delay and delayed C4 sweep, followed by multi-pitch and tempo validation, changed the added amplitude saw to 8 Hz at full depth and reduced LFO3's sync-ratio depth to 0.1. LFO4's 20 Hz rate modulation remains at 0.25. Reports are `target/nasty/modulation-final.json` and `target/nasty/modulation-final-{60,240}.json`; built-in WAVs are in `target/nasty/modulation-final/` and are byte-identical to the selected sweep candidate. The Phase 6 sections below retain their historical baseline.

| Pitch | Held RMS (reference) | Centroid Hz (reference) | Held envelope before → after | Full-tail envelope before → after |
| --- | ---: | ---: | ---: | ---: |
| C2 | 0.215067 (0.224185) | 1,226 (1,233) | 0.3943 → 0.4767 | 0.8873 → 0.9056 |
| C3 | 0.179585 (0.179252) | 2,179 (2,437) | 0.3023 → 0.4226 | 0.8830 → 0.9059 |
| C4 | 0.148095 (0.147276) | 4,484 (4,198) | 0.4722 → 0.4837 | 0.9006 → 0.9058 |
| C5 | 0.120654 (0.129100) | 5,915 (5,576) | 0.5442 → 0.4640 | 0.9177 → 0.9093 |

C2–C4 improve, but C5's held/full-tail envelope correlations and centroid get worse. At 60 BPM, held/full-tail envelope correlations improve from 0.3629/0.8780 to 0.5429/0.9038; at 240 BPM they improve from 0.4043/0.9193 to 0.4912/0.9367. The 60 BPM active duration increases from 9.166 to 9.378 seconds against the 9.126-second reference, so the tempo improvement is not uniform. The all-modulation/no-delay C4 envelope correlation improves from 0.3985 to 0.5864, while strict-dry audio is unchanged. Reports for those controls are in `target/nasty/modulation-final-controls.json`.

A 3 ms attack candidate was rejected: the 1 ms-block onset metric still reported zero and full-tail envelope correlation decreased at every pitch. Delay-mix and dry-level experiments did not produce an adopted change. Dry spectrum/level, early tails, C5, and direct waveform matching remain open.

## Phase 6 calibration, measured on 2026-11-05

Fresh pre-change C2/C3/C4/C5 renders and post-change built-in-preset renders use the same 120 BPM, velocity-110, two-second-note projects. Reports are `target/nasty/phase6-before.json` and `target/nasty/phase6-after.json`; audio is in the corresponding directories. The final preset WAVs are byte-identical to the selected `phase6-gain33` candidate.

Reproduce a report from the repository root with the following commands. Substitute `echo-final` for `phase6-after` in all three output paths for the current preset; the shown paths belong to the historical Phase 6 calibration:

```bash
cargo build --manifest-path compat/Cargo.toml -p oracle
for pair in c2:a17-c2 c3:a17-c3 c4:a17-wholebar-clean c5:a17-c5; do
  pitch=${pair%%:*}
  project=${pair#*:}
  compat/target/debug/oracle project render \
    "target/nasty/${project}.evil" "target/nasty/phase6-after/${pitch}.wav"
done
python3 -I tools/calibrate_nasty.py \
  --reference-dir target/nasty \
  --native-dir target/nasty/phase6-after \
  --output target/nasty/phase6-after.json
```

`tools/calibrate_nasty.py` uses only NumPy and the standard library. It accepts explicit arbitrary pairs with `--compare LABEL REFERENCE.wav NATIVE.wav`, plus configurable analysis rate, note duration, and release/early/late windows. It reports checksums, file and active durations, onset, held/full-file RMS, spectral centroid, six band energies (including 16–24 kHz at every pitch), held and full-tail 10 ms envelope correlations, waveform correlation, and release/early/late RMS. The JSON contains basenames and measurements, not copied audio or timestamps. Repeating the final command produced byte-identical JSON.

Method: linearly resample each reference channel to 48 kHz, take the stereo mean, and analyze the two-second held note with a Hann FFT. Centroid is magnitude-weighted for continuity with earlier A17 reports; bands use squared magnitude. Envelopes are non-overlapping 10 ms RMS blocks. Onset/activity use 1 ms RMS blocks at least max(0.1% of peak block RMS, -80 dBFS). Tail windows are release 2.0–2.5 s, early 3–4 s, and late 6–7 s.

### Held-note before/after metrics

Each cell is **before → after (NanoStudio reference)**. Band values are FFT energy in dB, not absolute SPL.

| Pitch | Held RMS | Centroid Hz | 16–24 kHz dB | 10 ms envelope correlation |
| --- | ---: | ---: | ---: | ---: |
| C2 | 0.213691 → 0.217147 (0.224185) | 1,281 → 1,186 (1,233) | 28.79 → 19.88 (7.48) | 0.3952 → 0.3943 |
| C3 | 0.178349 → 0.181255 (0.179252) | 2,014 → 2,183 (2,437) | 27.95 → 26.71 (23.74) | 0.3032 → 0.3023 |
| C4 | 0.147006 → 0.149428 (0.147276) | 3,972 → 4,423 (4,198) | 39.70 → 42.49 (44.38) | 0.4702 → 0.4722 |
| C5 | 0.120008 → 0.121771 (0.129100) | 5,878 → 5,800 (5,576) | 47.00 → 46.84 (50.23) | 0.5426 → 0.5442 |

C2's excessive 16–24 kHz energy falls by 8.91 dB. Its residual error is still +12.40 dB, so this is a reduction, not a band match. C3–C5 RMS remains within 5.7% of the references, C3/C5 centroid error decreases, and C4 centroid error is nearly unchanged in magnitude (-226 Hz before, +225 Hz after). Full-tail 10 ms envelope correlations improve as follows: C2 0.8770 → 0.8873, C3 0.8729 → 0.8830, C4 0.8888 → 0.9006, and C5 0.9078 → 0.9177.

### Tail before/after metrics

Each RMS cell is **before → after (NanoStudio reference)**. Active duration uses the 1 ms activity definition above, not the allocated WAV length.

| Pitch | Release RMS | Early RMS | Late RMS | Active seconds |
| --- | ---: | ---: | ---: | ---: |
| C2 | 0.111652 → 0.097704 (0.095623) | 0.019839 → 0.022607 (0.027439) | 0.001004 → 0.000698 (0.000739) | 6.135 → 7.342 (7.253) |
| C3 | 0.093053 → 0.081239 (0.082620) | 0.016459 → 0.018747 (0.023048) | 0.000834 → 0.000579 (0.000585) | 6.134 → 7.323 (7.254) |
| C4 | 0.076135 → 0.066804 (0.067739) | 0.013437 → 0.015363 (0.016845) | 0.000681 → 0.000474 (0.000455) | 6.135 → 7.325 (7.254) |
| C5 | 0.061690 → 0.054394 (0.059292) | 0.010873 → 0.012472 (0.014082) | 0.000551 → 0.000385 (0.000381) | 6.135 → 7.314 (7.253) |

All four late-tail RMS values are now within 6% of their references. Early tails remain 8.8–18.7% quieter, although all improve. C5's release RMS error increases in magnitude from +4.0% to -8.2%, while the other release errors decrease substantially. Reference onsets are 2–3 ms; native onsets are 0 ms. Native allocated files are 10.040 s because they reserve 16 delay taps, versus 8.626–8.821 s reference files; active durations are the more useful comparison and do not imply matching file lengths.

### Multi-tempo delay-cap follow-up

New verified static-tempo whole-bar references are `target/phase6/a17-60-nanostudio.wav` and `target/phase6/a17-240-nanostudio.wav`, from the self-contained `a17-60-ui.prj` and `a17-240-ui.prj` projects. `target/phase6/a17-tempo-checksums.txt` records their SHA-256 hashes. Before-cap reports are `target/phase6/a17-tempo-{60,240}.json`; capped reports are `target/phase6/a17-tempo-{60,240}-cap.json`.

A fixed-time 0.25 s candidate at 240 BPM first showed that the inferred beat-synced, 0.5 s-capped behavior was worth implementing. Nasty now uses `beats_per_cycle: 1.0` and `maximum_time_seconds: 0.5`, giving delay times 0.5/0.5/0.25 s at 60/120/240 BPM. The optional cap applies to fixed or beat-synced delays; `None` preserves legacy patches and the independent `tail_seconds` control is unchanged.

| BPM | Held RMS before → after (reference) | Centroid before → after (reference) | Full-tail envelope correlation | Active seconds before → after (reference) |
| --- | ---: | ---: | ---: | ---: |
| 60 | 0.159573 → 0.159573 (0.146528) | 4,483 → 4,483 (4,639) | 0.87796 → 0.87796 | 9.166 → 9.166 (9.126) |
| 240 | 0.136356 → 0.153885 (0.166470) | 4,292 → 4,090 (3,912) | 0.92156 → 0.91928 | 6.041 → 3.662 (3.626) |

| BPM | Release RMS before → after (reference) | Early RMS before → after (reference) | Late RMS before → after (reference) |
| --- | ---: | ---: | ---: |
| 60 | 0.071299 → 0.071299 (0.060996) | 0.005197 → 0.005197 (0.005598) | 0.000160 → 0.000160 (0.000124) |
| 240 | 0.057421 → 0.061453 (0.066906) | 0.012737 → 0.003931 (0.004846) | 0.002760 → 0.000164 (0.000152) |

At 240 BPM the cap improves held RMS error from -18.1% to -7.5%, narrows centroid error, raises held-note envelope correlation from 0.37492 to 0.40431, and brings active duration within 36 ms. Late RMS drops from 18.1× to 1.075× the reference; early RMS changes from 2.63× to 0.811×, so it is now 18.9% quiet. Full-tail envelope correlation decreases slightly by 0.00228 and is reported rather than hidden. The capped built-in 240 WAV is byte-identical to the fixed-time candidate. The 60 BPM WAV is byte-identical before/after, and all C2–C5 120 BPM WAVs plus `target/nasty/phase6-cap-after.json` are byte-identical to the Phase 6 outputs above.

Reproduce the tempo reports with:

```bash
for bpm in 60 240; do
  compat/target/debug/oracle project render \
    "target/nasty/a17-tempo-${bpm}.evil" \
    "target/phase6/a17-${bpm}-cap-native.wav"
done
python3 -I tools/calibrate_nasty.py \
  --compare bpm60 target/phase6/a17-60-nanostudio.wav target/phase6/a17-60-cap-native.wav \
  --note-seconds 4 --release-tail 4:4.5 --early-tail 6:7 --late-tail 9:10 \
  --output target/phase6/a17-tempo-60-cap.json
python3 -I tools/calibrate_nasty.py \
  --compare bpm240 target/phase6/a17-240-nanostudio.wav target/phase6/a17-240-cap-native.wav \
  --note-seconds 1 --release-tail 1:1.5 --early-tail 2:3 --late-tail 3.5:4 \
  --output target/phase6/a17-tempo-240-cap.json
```

### Measured changes and rejected alternatives

- Set gain 0.33, cutoff 18 kHz, release 0.04 s, delay feedback 0.56, and delay wet mix 0.25. Retain the previous tuning, sync ratios, LFO rates/depths, and 0.3-per-octave pitch gain. Use a one-beat delay capped at 0.5 s through the new opt-in `maximum_time_seconds`; 60/120 BPM audio is unchanged and 240 BPM uses the measured 0.25 s delay.
- Add opt-in `amplitude_transition_seconds` to LFOs. Nasty's added amplitude saw uses 2/48,000 s, applying PolyBLEP over two frames at 48 kHz. Zero preserves legacy raw modulation. The transition is deterministic and shared by offline/live voice rendering.
- Reserve 16 delay taps instead of eight in mono, stereo, automated, and typed-insert paths. The old allocation cut off audible content at 6.135 s; the new allocation exposes the calibrated tail through approximately 7.3 s of activity.
- A cutoff sweep alone could not fix C2: even very low cutoffs left a roughly 25 dB 16–24 kHz floor. Removing only the amplitude saw dropped that band to 0.15 dB, identifying post-filter amplitude-reset aliasing as the dominant source. Master/voice limiter bypass experiments did not remove the floor.
- One-pole amplitude smoothing near 400–800 Hz could approach the high-band target but destroyed legitimate 8–16 kHz energy and dropped C2 centroid near 800 Hz. Wider PolyBLEP transitions had the same problem. Two frames were selected as the measured balance; they do not claim exact source-filter equivalence.

### Phase 6 dry/all-modulation controls

`target/nasty/phase6-controls.json` compares Phase 6 controls with `a17-strict-dry-nanostudio.wav` and `a17-all-nanostudio.wav`; patches and WAVs are under `target/nasty/phase6-controls/`. Delay wet mix is zero in both native controls, and strict-dry also removes all LFO lanes. Note (re-verified 2026-12-24): `a17-strict-dry-nanostudio.wav` zeroed Eden record field `136` (`0.2`, delay time) rather than field `137` (`0.35`, X-Delay dry/wet mix), so the capture still carries X-Delay repeats rather than a completely dry tail; its pre-echo window (`< 0.375 s`) remains valid for the `-53 dB` harmonics 5/10/15 square-sync null observation above. See the modulation follow-up above for current controls.

| Control | Native RMS | Reference RMS | Native centroid | Reference centroid | 10 ms envelope correlation |
| --- | ---: | ---: | ---: | ---: | ---: |
| Strict dry | 0.145597 | 0.199008 | 4,706 Hz | 7,102 Hz | -0.0788 |
| All modulation, no delay | 0.120395 | 0.156408 | 4,749 Hz | 4,170 Hz | 0.3985 |

These controls expose substantial remaining dry level/spectrum and no-tail differences. They are diagnostics, not evidence of isolated-LFO or sample parity.

Verification for Phase 6 (136 synth tests and 26 shared-renderer tests passed in each workspace, with strict package clippy clean):

```bash
cargo test -p evil-synth
cargo test -p evil-render
cargo clippy -p evil-synth --all-targets -- -D warnings
cargo clippy -p evil-render --all-targets -- -D warnings
cargo test --manifest-path compat/Cargo.toml -p evil-synth
cargo test --manifest-path compat/Cargo.toml -p evil-render
cargo clippy --manifest-path compat/Cargo.toml -p evil-synth --all-targets -- -D warnings
cargo clippy --manifest-path compat/Cargo.toml -p evil-render --all-targets -- -D warnings
```

## Historical measurements on 2026-10-30

Mono mean of stereo channels, with the reference linearly resampled to 48 kHz. Spectral metrics cover the two-second held note. Tail RMS covers 3–4 seconds and 6–7 seconds respectively.

| Metric | Initial native | Calibrated native | With LFO4 routing | Open-filter native | Rhythmic native | Multi-pitch native | NanoStudio reference |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Held-note RMS | 0.540583 | 0.146235 | 0.146146 | 0.144813 | 0.145897 | 0.146639 | 0.147276 |
| Spectral centroid | 1,752 Hz | 3,930 Hz | 3,400 Hz | 4,133 Hz | 4,243 Hz | 3,992 Hz | 4,198 Hz |
| Waveform correlation | -0.0283 | 0.0038 | 0.0294 | 0.0448 | 0.0460 | 0.0499 | 1.0 |
| 10 ms RMS envelope correlation | — | — | — | 0.0789 | 0.4841 | 0.4689 | 1.0 |
| RMS at 3–4 seconds | 0.001685 | 0.008993 | 0.009408 | 0.010710 | 0.013297 | 0.013412 | 0.016845 |
| RMS at 6–7 seconds | 0 | 0.000373 | 0.000397 | 0.000447 | 0.000612 | 0.000679 | 0.000455 |

Changes:

- Interpret resonant filter `stages` as 6 dB/octave units: four units now use two 12 dB SVF stages, not four.
- Anchor filter key tracking at middle C, independently of the oscillators' A4 pitch reference.
- Calibrate A17 to gain 0.27, cutoff 5.5 kHz, 24 dB slope, 0.5-second delay at 120 BPM, and 55% feedback. The delay remains 20% wet.
- Add A17's fourth LFO as a 20 Hz square lane that modulates LFO3's rate, calibrated to 0.25 relative depth. This improves RMS and correlation but reduces the centroid versus the previous approximation, so it is not uniformly closer on every metric.
- Remove limiter-induced DC only for sync-based sounds, including their final stereo mixes. The strict dry reference has essentially no sub-200 Hz energy; the native sync path previously had a 0.0394 DC offset.
- Add explicit naive-square and square-LFO options without changing existing bandlimited oscillators.
- Match the dry reference's harmonic structure with a 1.25 base sync ratio, 15.5-cent tuning correction, and a near-open 20 kHz non-resonant 24 dB filter. Set gain to 0.31 for the shared stereo project renderer. This removes the previous exaggerated 4–8 kHz resonance and restores much of the missing 8–16 kHz energy, improving both centroid and waveform correlation.
- Clamp key-tracked cutoff to the processing limit before per-note patch validation, so the near-open filter also renders notes above middle C instead of rejecting them.
- Decode LFO3's source sync mode 6 as sixteenth-note timing, giving 8 Hz at the 120 BPM reference tempo. Make LFO-to-LFO rate modulation phase-continuous, use 0.15/0.20 sync-ratio depths, and add an 8 Hz saw-down amplitude-articulation lane at 0.95 depth. Jointly calibrate gain to 0.34 and cutoff to 15 kHz with the original delay. This raises 10 ms envelope correlation from 0.0789 to 0.4841 while retaining close RMS, centroid, and waveform-correlation matches.
- Slow the added amplitude articulation to 4 Hz after multi-pitch listening and comparison, while retaining LFO3 at 8 Hz. Add a 0.3-per-octave pitch-gain control around middle C to match the source's much stronger low-note output and quieter high-note output. C2's 0–200 Hz band now measures 78.52 dB versus the reference's 78.46 dB.
- Add `beats_per_cycle` and ordered tempo-change events through native project, mono, and stereo-mix rendering. Nasty's LFO3 now uses 0.25 beats/cycle and its amplitude lane 0.5, so both follow 60/120/240 BPM projects and mid-song tempo changes rather than remaining fixed at the reference rate. Add shared offline/live sync-reset anti-aliasing for square and saw voices.

## Isolation fixtures

`target/nasty/isolation-v2/` contains bank variants for dry, vibrato, LFO2, LFO3, LFO4, and all modulation. `MANIFEST.json` records the preset fields and enabled lanes, but its only accepted captures are the strict-dry and all-modulation/no-delay controls: `target/nasty/a17-strict-dry-nanostudio.wav` and `target/nasty/a17-all-nanostudio.wav`. Accepted isolated individual-LFO captures are absent. In the native controls delay wet mix is zero; in the source `a17-strict-dry-nanostudio.wav` capture, field `136` (delay time) was zeroed rather than field `137` (X-Delay dry/wet mix, `0.35`), so the capture still retains X-Delay repeats after the note-on pre-echo window.

Earlier captures under `target/nasty/isolation/` left LFO4 active and must not be treated as fully isolated references. Maximum-cutoff and mode-zero experiments did not provide a true filter bypass, so raw-oscillator claims are intentionally avoided.

## Historical multi-pitch fixtures

The table and `beatsync-{c2,c3,c4,c5}.wav` outputs below are retained only as the 2026-10-30 baseline history; they are stale. Use the echo follow-up above for current code.

C2, C3, and C5 references use the same NanoStudio-saved whole-bar project as the clean C4 control, changing only the single note through the binary pattern editor. Each capture includes the release/effect tail. The corrected C2 capture has a verified 66 Hz fundamental; an earlier archive-import attempt that still rendered C4 was discarded.

| Pitch | Native RMS | Reference RMS | Native centroid | Reference centroid | 10 ms envelope correlation |
| --- | ---: | ---: | ---: | ---: | ---: |
| C2 | 0.210825 | 0.224185 | 1,298 Hz | 1,233 Hz | 0.3962 |
| C3 | 0.177461 | 0.179252 | 2,029 Hz | 2,437 Hz | 0.3045 |
| C4 | 0.146639 | 0.147276 | 3,992 Hz | 4,198 Hz | 0.4689 |
| C5 | 0.119829 | 0.129100 | 5,899 Hz | 5,576 Hz | 0.5411 |

References: `target/nasty/a17-c2-nanostudio.wav` (SHA-256 `80a2ab2a8d646b0bb020c68abcc204f73f96cfd8847bd778f975801f7e0ccea0`), `target/nasty/a17-c3-nanostudio.wav` (`76fbbd16d4a5200a5c524595fda24555e91e581440c42eae3d71513a8145626c`), and `target/nasty/a17-c5-nanostudio.wav` (`62295036c51c2fa6fcd71daf9b817e65eaa86e35050c43de8f9a492524040c1f`). Native outputs are `target/nasty/beatsync-{c2,c3,c4,c5}.wav`.

C2's 0–200 Hz energy is now effectively matched, but its 16–24 kHz band remains too strong (28.8 dB versus 7.48 dB), and C3/C5 still have different spectral shapes. These differences prevent a 1:1 claim despite close pitch-dependent RMS.

## Rhythmic modulation

The source UI and preset record confirm that LFO3 has **Beat Sync** enabled with sync mode **6**. At the 120 BPM reference tempo this maps to sixteenth notes, or 8 Hz; LFO2 and LFO4 remain free-running. The built-in preset now uses that LFO3 rate, phase-continuous LFO-rate modulation, and a calibrated 8 Hz amplitude-articulation lane. Both lanes use `beats_per_cycle: 0.25` and follow the project's complete tempo map.

## Remaining differences

This is a closer original-synthesis recreation, **not a 1:1, sample-equivalent, or sample-identical instrument**. Current direct held-note waveform correlation remains low (C2 -0.0072, C3 0.0575, C4 0.0534, C5 -0.1130). C2's 16–24 kHz band remains 13.10 dB too strong, early delay tails remain 3.3–14.0% quieter, C5 RMS remains 5.1% low, and dry/no-delay controls retain large level, spectrum, and duration gaps. The 2–3 ms reference onset offset, exact LFO phase/depth behavior, envelope curves, and feedback mapping remain unresolved. Matching RMS, centroid, envelope correlation, or individual tail windows must not be treated as audio equivalence.

Static 60/120/240 BPM whole-bar references have now been measured, but this is not blanket multi-tempo or sample parity. At 60 BPM, native held RMS remains 10.4% high, active duration is 237 ms long, and release/late-tail differences remain; at 240 BPM, held RMS remains 6.7% low and early tail RMS is 15.9% low, although held/full-tail envelope correlations remain above their Phase 6 values. No mid-song tempo-change reference or accepted isolated individual-LFO capture is available. The strict-dry and all-modulation controls do not fill those gaps.

The blank `oracle song create` template also failed NanoStudio 1.42's project-open acceptance check. The reference fixture therefore uses the official Minimal project structure with its sequence replaced, which reopened successfully with the full-bar part.

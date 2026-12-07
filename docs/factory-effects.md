# B51.FM Zapper and B59.Falling Down reference comparison

Local compatibility research only. NanoStudio-derived projects and reference WAVs remain under `target/`; both native presets use original deterministic synthesis and contain no copied reference audio.

## Fixtures and bank observations

References are user-owned NanoStudio 1.42 stereo PCM16 mixdowns at 44,100 Hz, with instrument/master gain 1, master effects disabled, and **Entire Song** plus **Render tail**. Each case is one velocity-110 note at 120 BPM with a two-second gate. The projects were cloned from the verified clean B14 fixtures, changing only Eden 1's preset selector: Global B uses `256 + zero-based preset index`, giving 307 for B51 and 315 for B59. NanoStudio displayed `B51.FM Zapper` and `B59.Falling Down` when each fixture opened.

`GlobalB.bnk` SHA-256 is `b82084ffc5ac82565d5861113ee1216fd1a99a1a9bc34fd34ab68f853c26adbf`. The bank has 64 named 636-byte records after a 12-byte header, followed by an empty-slot record and sample-name table. Each preset record has a 32-byte name followed by 151 little-endian 32-bit fields. For these two records, fields 31/32/33/34/35 carry attack, decay, release, sustain, and envelope amount; field 36 carries amplitude inversion. Release precedes sustain in the binary record, unlike the page's control order. Native envelope seconds are calibrated values, not direct copies of source rates.

FM Zapper uses oscillator waveform IDs 24 and 22, mapped to native SawSoft and SawEven approximations, a 5.243 Hz sine pitch lane, and insert chorus. Its reference shows approximately 120-cent vibrato; the raw transpose/fine-tune fields are zero and the detune field is 0.11, so the native oscillators use a centered -5.5/+5.5-cent split rather than a shared flat offset. Falling Down uses noise for both oscillator IDs, a source inversion mark, and a 0.483443 Hz triangle lane routed into the filter. The native patches retain the source Send 2 defaults of 0.13 and 0.28 respectively, although the clean reference renders bypass mixer sends; both source performance pages route the knob independently to Send 1.

| Case | Reference SHA-256 |
| --- | --- |
| FM Zapper C2 | `5c1b02e77e11e76e93d823626f7204c544565427b3dddce5e30a72c63319e25a` |
| FM Zapper C3 | `1af85f648634faa58ad3f90a20df1d41aabaf7240c28f0083b699b7c2b8f7593` |
| FM Zapper C4 | `11e22394622c4a8e1fff633b90f2ce773f1020c956f8ba67842e2b2ea79a272a` |
| FM Zapper C5 | `75f4be659732e014d488b394992e014931cc334e2cf7dbb002cc014d76377dc6` |
| Falling Down C2 | `005e78f46e8027bbb2aac6fb054e96136be6b27d2112e7a4ec77e7f26b9df228` |
| Falling Down C3 | `4c9d5cfb3911a08fc52a4a547a675b5dd0ab47014e75a9f5cd00f395656c72d3` |
| Falling Down C4 | `b555997ee0c6dc47da07f75efeb80858bd780207c23689b09cbfdf1233dea67a` |
| Falling Down C5 | `b5370bf38d5977570b94be9f0dd87d222b12052f5b4ee8e0f0d27d418ec2a405` |

## Reproduction

From the repository root:

```bash
cargo run -p evil-synth --example phase6_render -- \
  --preset fm-zapper \
  --output-dir target/factory-effects/native/fm-zapper \
  --dump-patch target/factory-effects/native/fm-zapper.json \
  --cases c2,c3,c4,c5
cargo run -p evil-synth --example phase6_render -- \
  --preset falling-down \
  --output-dir target/factory-effects/native/falling-down \
  --dump-patch target/factory-effects/native/falling-down.json \
  --cases c2,c3,c4,c5
python3 -I tools/calibrate_factory_effects.py
```

The renderer uses the built-in preset at 48 kHz, the shared stereo mixer, track/master gain 1, center pan, and no channel inserts or sends. Instrument delay remains enabled. Place the local captures at `target/factory-effects/references/{slug}-{label}.wav`, where `slug` is `fm-zapper` or `falling-down` and `label` is `c2`, `c3`, `c4`, or `c5`; this flat reference layout intentionally differs from the per-preset native directories. `tools/calibrate_factory_effects.py` and its shared `calibrate_phase6_audio.py` helper require only NumPy and the standard library. Custom tail windows must begin at or after the two-second note gate.

References are linearly resampled per channel and averaged to mono for level/spectrum/envelope measurements; stereo difference is measured separately before averaging. The report includes checksums/source format, RMS, peaks, onset and active duration, spectral centroid and six bands, five time windows, release/early/late RMS, stereo difference, waveform correlation, and held/full-tail 10 ms RMS-envelope correlation and log-envelope RMSE. Full tails zero-pad the shorter file. Pitch estimates are omitted for Falling Down because its oscillators are noise. JSON contains basenames and measurements, not audio, timestamps, or absolute paths.

## Selected native synthesis

NanoStudio's B51 effects page displays **Chorus** for its second insert, not a beat-synced delay. The native 500 ms stereo-cross delays below are fixed-time approximations chosen by the measured tails, not decoded source delay settings or claims of tempo synchronization.

- **FM Zapper:** SawSoft/SawEven oscillators at -5.5/+5.5 cents, 120-cent key-reset 5.243 Hz sine vibrato, a resonant 1.8 kHz low-pass with 0.25-per-octave key tracking, calibrated amplitude/filter envelopes, and 500 ms stereo-cross delay at 0.57 feedback, 0.10 wet mix, 0.75 right-time ratio, and a six-second allocated tail. Gain 0.18 and pitch gain 0.635 per octave balance the four measured levels. The high-drive waveshaper and shared -11-cent candidates were rejected: one was too bright, while the other put both oscillators flat despite the centered source detune evidence.
- **Falling Down:** two deterministic noise oscillators, a non-inverted 75 ms attack/300 ms decay/0.20-sustain envelope, a resonant 2.8 kHz low-pass with 1.1-per-octave key tracking and a -2-octave key-reset triangle filter lane, plus 500 ms stereo-cross delay at 0.79 feedback, 0.35 wet mix, 0.50 right-time ratio, and a nine-second allocated tail. Gain 0.021 and pitch gain 0.20 per octave balance the measured pitches. The source inversion mark was not copied blindly: short-gate references showed that the shared native inversion produced large level swings and a release swell that the source does not have. The selected non-inverted envelope matches the 50 ms and two-second C4 levels, while longer short gates remain too loud.

## Measured results

Each cell is **native (reference)**. RMS and centroid cover the two-second held note; correlation uses the complete zero-padded 10 ms envelope.

| Preset | Pitch | Held RMS | Centroid Hz | Full-tail envelope correlation | Active seconds |
| --- | --- | ---: | ---: | ---: | ---: |
| FM Zapper | C2 | 0.165796 (0.198021) | 1,455 (1,542) | 0.8621 | 5.853 (6.489) |
| FM Zapper | C3 | 0.135699 (0.167315) | 1,695 (1,704) | 0.8548 | 5.950 (6.261) |
| FM Zapper | C4 | 0.118649 (0.118090) | 2,067 (2,091) | 0.8606 | 5.917 (5.601) |
| FM Zapper | C5 | 0.066532 (0.091491) | 2,384 (2,312) | 0.7189 | 5.525 (5.672) |
| Falling Down | C2 | 0.036736 (0.038053) | 4,851 (4,619) | 0.5445 | 9.832 (10.550) |
| Falling Down | C3 | 0.036441 (0.029714) | 9,338 (6,264) | 0.6158 | 9.868 (10.538) |
| Falling Down | C4 | 0.020188 (0.018925) | 9,294 (8,794) | 0.7463 | 10.049 (10.419) |
| Falling Down | C5 | 0.015257 (0.014134) | 11,270 (11,270) | 0.6210 | 9.535 (8.266) |

FM Zapper's centroid error is within approximately 6% at every pitch, and C4's active duration is within 0.32 seconds. Falling Down's C4 held RMS is within 7% and its C5 centroid is effectively equal; C3's level and spectrum remain explicit outliers. These are calibrated original-synthesis approximations, not sample equivalence.

### Short gates

Additional C4 references use 50, 125, and 250 ms gates (26, 64, and 128 ticks at 256 ticks/quarter and 120 BPM). Each cell is **native (reference)**; post-gate RMS covers the following 500 ms. These cases are included in `comparison.json` as `short_gates` when the local WAVs are present.

| Gate | Held RMS | Post-gate RMS |
| --- | ---: | ---: |
| 50 ms | 0.011195 (0.011253) | 0.007581 (0.008370) |
| 125 ms | 0.018473 (0.010480) | 0.013222 (0.008968) |
| 250 ms | 0.022258 (0.010616) | 0.011083 (0.009931) |

The selected envelope matches the 50 ms gate and eliminates the inverted-release swell. The 125/250 ms held levels remain 76%/110% high, so short-gate behavior is measured but not claimed equivalent.

## Remaining differences

FM Zapper remains 16% quiet at C2, 19% quiet at C3, and 27% quiet at C5. Its full-tail correlation drops at C5, its early low-note tails are too quiet, and its stereo width is below the reference. Exact source wavetables, nonlinear pitch response, envelope curves, chorus filtering, and onset timing remain unresolved.

Falling Down's C3 held RMS is 23% high and its centroid is 49% high. Early and release-window tails are quiet throughout the long references, with release RMS 0.0119/0.0468 at C2 and 0.0067/0.0278 at C5 (native/reference). Stereo difference remains low at every pitch, and C5's native/reference peaks are 0.071/0.244. C5 is 1.27 seconds longer than the reference while C2–C4 are within 0.81 seconds. The 125/250 ms gates also remain loud. A single global envelope and delay cannot reproduce every source duration exactly. The native seeded noise is not the source noise sequence, so direct waveform matching is neither expected nor claimed.

The long references cover C2–C5 at velocity 110, two-second gates, and 120 BPM; additional C4 references cover 50/125/250 ms gates. Other pitches, velocities, gates, performance gestures, and tempo-dependent behavior remain unverified.

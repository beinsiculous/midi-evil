# NanoStudio factory-effect reference comparisons

Local compatibility research only. NanoStudio-derived projects and reference WAVs remain under `target/`; all four native presets use original deterministic synthesis and contain no copied reference audio.

## Fixtures and bank observations

References are user-owned NanoStudio 1.42 stereo PCM16 mixdowns at 44,100 Hz, with instrument/master gain 1, master effects disabled, and **Entire Song** plus **Render tail**. Each case is one velocity-110 note at 120 BPM with a two-second gate. The projects were cloned from the verified clean B14 fixtures, changing only Eden 1's preset selector: Global B uses `256 + zero-based preset index`, giving 307 for B51, 308 for B52, 309 for B53, and 315 for B59. NanoStudio displayed `B51.FM Zapper`, `B52.Congregation`, `B53.Unoffensive`, and `B59.Falling Down` when each fixture opened.

`GlobalB.bnk` SHA-256 is `b82084ffc5ac82565d5861113ee1216fd1a99a1a9bc34fd34ab68f853c26adbf`. The bank has 64 named 636-byte records after a 12-byte header, followed by an empty-slot record and sample-name table. Each preset record has a 32-byte name followed by 151 little-endian 32-bit fields. For these records, fields 31/32/33/34/35 carry attack, decay, release, sustain, and envelope amount; field 36 carries amplitude inversion. Release precedes sustain in the binary record, unlike the page's control order. Native envelope seconds are calibrated values, not direct copies of source rates.

FM Zapper uses oscillator waveform IDs 24 and 22, mapped to native SawSoft and SawEven approximations, a 5.243 Hz sine pitch lane, and insert chorus. Its reference shows approximately 120-cent vibrato; the raw transpose/fine-tune fields are zero and the detune field is 0.11, so the native oscillators use a centered -5.5/+5.5-cent split rather than a shared flat offset. Falling Down uses noise for both oscillator IDs, a source inversion mark, and a 0.483443 Hz triangle lane routed into the filter. The native patches retain the source Send 2 defaults of 0.13 and 0.28 respectively, although the clean reference renders bypass mixer sends; both source performance pages route the knob independently to Send 1.

Congregation's source page displays Organ 4 at +12 semitones and Organ 2 at -12 semitones, filter off, and chorus enabled. Its approximately 11-cent measured tuning offset is centered as +1211/-1189 cents in the native octave-split oscillators. Unoffensive selects the factory Pad7 sample oscillator, a 24 dB low-pass with key tracking, and a 4.41 Hz random-step lane routed to filter-envelope amount; its chorus is disabled. Native Unoffensive uses original SawSoft/Sine3 synthesis rather than the source sample. Both source pages route the knob independently to Send 1. Congregation retains its source Send 1 default of 0.495; Unoffensive's source sends are zero.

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
| Congregation C2 | `272bd3a4cf82aab9d8dbd00f1c25b4537b539a31cd60eafed10179292a5da9fd` |
| Congregation C3 | `fa983b689fbaa5a8339b06ca3c6b22753e59fd168f1872e4cc5fa5718160d451` |
| Congregation C4 | `bd05b504e5211c391044dc7bb87954e4cc6bf0383efe5ad20f2a73536f4fa3a7` |
| Congregation C5 | `058472a4400d1daeb2e0b0298e9ca8785cd250801210feceec3b300fa6379a55` |
| Unoffensive C2 | `0bdb24bb38faa5f33021f984c870706838adb94d251bdc7d66a442b60bd00bce` |
| Unoffensive C3 | `881908bbb664604715761819dfcf2d1e10704be9c23cf5c3c3f0ccf62d545d90` |
| Unoffensive C4 | `84d740c79a37ddec2453dd2672de93da51637b59781249ef29c3994ba7f0f575` |
| Unoffensive C5 | `74e233f4c34849c5274ca27d562aa27ddb9953d579ccbb460b16d9be30027c60` |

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
cargo run -p evil-synth --example phase6_render -- \
  --preset congregation \
  --output-dir target/factory-effects/native/congregation \
  --dump-patch target/factory-effects/native/congregation.json \
  --cases c2,c3,c4,c5
cargo run -p evil-synth --example phase6_render -- \
  --preset unoffensive \
  --output-dir target/factory-effects/native/unoffensive \
  --dump-patch target/factory-effects/native/unoffensive.json \
  --cases c2,c3,c4,c5
python3 -I tools/calibrate_factory_effects.py
```

The renderer uses the built-in preset at 48 kHz, the shared stereo mixer, track/master gain 1, center pan, and no channel inserts or sends. Instrument delay remains enabled. Place the local captures at `target/factory-effects/references/{slug}-{label}.wav`, where `slug` is `fm-zapper`, `falling-down`, `congregation`, or `unoffensive` and `label` is `c2`, `c3`, `c4`, or `c5`; this flat reference layout intentionally differs from the per-preset native directories. `tools/calibrate_factory_effects.py` and its shared `calibrate_phase6_audio.py` helper require only NumPy and the standard library. Custom tail windows must begin at or after the two-second note gate.

References are linearly resampled per channel and averaged to mono for level/spectrum/envelope measurements; stereo difference is measured separately before averaging. The report includes checksums/source format, RMS, peaks, onset and active duration, spectral centroid and six bands, five time windows, release/early/late RMS, stereo difference, waveform correlation, and held/full-tail 10 ms RMS-envelope correlation and log-envelope RMSE. Full tails zero-pad the shorter file. Pitch estimates are omitted for Falling Down because its oscillators are noise. JSON contains basenames and measurements, not audio, timestamps, or absolute paths.

## Selected native synthesis

NanoStudio's B51/B52 effects pages display **Chorus** for the second insert; B53's chorus is disabled. The native stereo-cross delays below are fixed-time approximations chosen by measured stereo width and tails, not decoded source delay settings or claims of tempo synchronization.

- **FM Zapper:** SawSoft/SawEven oscillators at -5.5/+5.5 cents, 120-cent key-reset 5.243 Hz sine vibrato, a resonant 1.8 kHz low-pass with 0.25-per-octave key tracking, calibrated amplitude/filter envelopes, and 500 ms stereo-cross delay at 0.57 feedback, 0.10 wet mix, 0.75 right-time ratio, and a six-second allocated tail. Gain 0.18 and pitch gain 0.635 per octave balance the four measured levels. The high-drive waveshaper and shared -11-cent candidates were rejected: one was too bright, while the other put both oscillators flat despite the centered source detune evidence.
- **Falling Down:** two deterministic noise oscillators, a non-inverted 75 ms attack/300 ms decay/0.20-sustain envelope, a resonant 2.8 kHz low-pass with 1.1-per-octave key tracking and a -2-octave key-reset triangle filter lane, plus 500 ms stereo-cross delay at 0.79 feedback, 0.35 wet mix, 0.50 right-time ratio, and a nine-second allocated tail. Gain 0.021 and pitch gain 0.20 per octave balance the measured pitches. The source inversion mark was not copied blindly: short-gate references showed that the shared native inversion produced large level swings and a release swell that the source does not have. The selected non-inverted envelope matches the 50 ms and two-second C4 levels, while longer short gates remain too loud.
- **Congregation:** two SawEven oscillators at +1211/-1189 cents approximate the source's bright octave-split organs. A 3 ms attack, 400 ms decay, 0.75 sustain and 5 ms release match the abrupt dry note-off. A 47 ms stereo-cross delay at the maximum 0.95 feedback, 0.19 wet mix and 0.75 right-time ratio approximates the dense measured tail. Gain 0.84 and low-note-favoring pitch gain 0.60 per octave balance C2–C5. The native 20 kHz low-pass and zero-depth random-step lane keep all performance axes usable with negligible change to the calibrated neutral render; the source filter itself is off.
- **Unoffensive:** SawSoft/Sine3 oscillators replace the source Pad7 sample with original synthesis. A 20 ms attack, 500 ms decay, 0.75 sustain and 5.5-second linear release approximate the held note and long decay. A fixed 3 kHz resonant low-pass avoids the release swell produced by a decreasing native filter envelope; a 4.41 Hz key-reset random-step lane adds 0.2-octave filter movement. A zero-feedback 20 ms stereo-cross delay at 0.10 wet mix approximates stereo width without extending the tail. Gain 0.743 and pitch gain 0.40 per octave balance the measured levels under the renderer's per-note gain cap.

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
| Congregation | C2 | 0.238181 (0.244871) | 1,820 (1,116) | 0.9759 | 6.267 (6.726) |
| Congregation | C3 | 0.225564 (0.240185) | 3,050 (2,569) | 0.9789 | 5.946 (6.434) |
| Congregation | C4 | 0.180696 (0.186846) | 3,735 (3,907) | 0.9799 | 6.327 (6.323) |
| Congregation | C5 | 0.124736 (0.137146) | 5,176 (4,695) | 0.9726 | 6.559 (7.138) |
| Unoffensive | C2 | 0.270344 (0.304234) | 704 (952) | 0.8180 | 7.496 (7.195) |
| Unoffensive | C3 | 0.239810 (0.239919) | 1,184 (1,845) | 0.8450 | 7.494 (7.403) |
| Unoffensive | C4 | 0.202448 (0.210791) | 1,738 (2,314) | 0.8521 | 7.493 (8.048) |
| Unoffensive | C5 | 0.188370 (0.196461) | 2,383 (2,189) | 0.7803 | 7.492 (7.777) |

FM Zapper's centroid error is within approximately 6% at every pitch, and C4's active duration is within 0.32 seconds. Falling Down's C4 held RMS is within 7% and its C5 centroid is effectively equal; C3's level and spectrum remain explicit outliers. Congregation's held RMS is within 10% at every pitch, with 0.9726–0.9799 full-tail correlations and C4 active duration within 0.01 seconds. Unoffensive's C3/C4/C5 held RMS is within 5%, C2 remains 11% low, and full-tail correlations are 0.7803–0.8521. These are calibrated original-synthesis approximations, not sample equivalence.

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

Congregation's centroid remains 63% high at C2, 19% high at C3 and 10% high at C5 despite a close C4 match. Its native tail is 0.46–0.49 seconds short at C2/C3 and 0.58 seconds short at C5. C5 stereo difference is low, and the feedback-delay approximation is not the source chorus circuit or its exact spectrum. The 20 kHz native filter and zero-depth lane are native performance conveniences, not claims that the source filter was enabled. The per-note gain cap flattens approximately velocity 66–127 at C2 and 100–127 at C3, so low-note accents are not preserved.

Unoffensive's C2 level is 11% low and its C3/C4 centroids are 36%/25% low. The fixed native filter cannot reproduce the source sample's non-monotonic pitch/spectrum response, and the shared linear release leaves native/reference release-window RMS at 0.2550/0.2019 for C2, 0.1867/0.1637 for C4, and 0.1609/0.1633 for C5. Native active duration is 7.493 seconds at C4 versus 8.048 seconds. Stereo difference is below the source at C2/C3/C5, and the deterministic random-step sequence is not the source sequence. The per-note gain cap flattens approximately velocity 98–127 at C2, limiting low-note accents. No Pad7 sample audio is embedded or copied.

The long references cover C2–C5 at velocity 110, two-second gates, and 120 BPM; additional Falling Down C4 references cover 50/125/250 ms gates. Other pitches, velocities, gates, performance gestures, and tempo-dependent behavior remain unverified.

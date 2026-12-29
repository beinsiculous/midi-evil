# NanoStudio factory-effect reference comparisons

Local compatibility research only. NanoStudio-derived projects and reference WAVs remain under `target/`; all six native presets use original deterministic synthesis and contain no copied reference audio.

## Refit against direct recordings (2026-12-29)

This section replaces the calibration of every preset in the table below; the sections after it are the record of the earlier one. NanoStudio was driven through a private copy, so any preset, note and edited record could be recorded in seconds. Each preset played C2, C3, C4 and C5 for two seconds at velocity 110, a short C4, and a C4 at velocity 64, at 120 BPM with the master effects and both send effects off. The earlier fixtures left the sends on, so their long tails belonged to NanoStudio's shared reverb and delay and not to the preset.

The error is the mean of four parts, lower being closer: third-octave spectrum in dB, 50 ms envelope in dB, stereo width, and how the spectrum is distributed over time in dB. Each note is level-matched first. Random lanes never line up step for step with the source, so the presets that use them cannot approach zero.

| Preset | Before | After | What was wrong |
| --- | --- | --- | --- |
| Evil-303 | 6.2 | 2.4 | The filter falls for 0.45 s and holds; it fell too fast, and a delay stood in for the send |
| Sync Up | 8.8 | 4.0 | A gated random sync pattern in sixteenths, not a wobble |
| FM Zapper | 9.8 | 4.3 | The low-pass zaps downward every sixteenth |
| Congregation | 8.4 | 2.1 | Organ partials, not two saws |
| Gremlins | 11.0 | 4.9 | Two waveform spectra, and wavering pitch |
| Wah Sync | 10.5 | 5.1 | One slow resonant band-pass sweep with an echo, not random steps |
| Restrain Order | 11.2 | 3.0 | A ring of two saws a fifth apart that opens slowly |
| Random Cue | 10.5 | 6.6 | A resonant random step every sixteenth, not a sine sweep |
| Space Birdies | 11.9 | 7.0 | Still the weakest: the source puts vibrato on one ring oscillator only |
| 70s Sci-Fi | 11.0 | 4.2 | Random pitch steps against a fixed tone |
| Gasping | 19.7 | 5.6 | A sustained driven band-pass tone, not noise |
| Falling Down | 8.1 | 4.7 | Two saws through a sinking high-pass, not noise |
| Ringleader | 8.9 | 4.0 | A square ring-modulated an octave up, with a slow swell |

Max Nasty barely moves on this measure (1.6 to 1.5) because its fault was level: see `docs/a17-nasty.md`. Iron Glocken, Unoffensive and Plucky Loop are unchanged; the last two play factory samples in NanoStudio, which MIDI Evil does not copy. Droid Riser has no NanoStudio source and is now a smooth 750 Hz to 11 kHz sweep whose level alone pumps.

A voice's gain, after velocity and pitch gain, is capped at 1. Space Birdies, Falling Down and 70s Sci-Fi need nearly all of it, so their pitch gain is held to a slope that keeps C2 under the cap up to velocity 100. Above that, C2 gets no louder.

A project stores a factory sound by name, so a saved project that uses one of these presets plays the new calibration. Random Cue also changed from one gliding voice to chords, and Evil-303 no longer carries its own delay. To keep an old sound, save it as a patch file from an earlier build.

Mono and Legato notes now glide from the pitch being heard, over the full glide time, however long the voice has been sounding. A legato note later than the glide time used to jump.

A tracked filter now follows a glide, as it already followed a pitch bend, instead of jumping to the new note's cutoff. Every patch with both `glide_seconds` and `key_tracking` sweeps its filter during the slide, so a saved project using one renders its glides slightly differently from before.

Record fields, numbered from zero after the 32-byte name and checked by editing one at a time and recording the result or reading the edit page:

- 0 detune; 2 and 3 the two sends; 7 and 11 waveforms A and B; 8 and 12 their transposes; 14 oscillator mode (mix, ring 1, ring 2, sync, sample); 16 mix, or the sync ratio in sync mode.
- 24 filter type (off, low, band, high); 27 resonance.
- 31 to 36 filter envelope and 39 to 44 amplitude envelope: attack, decay, sustain, release, amount, invert. An envelope time knob at `k` takes about `10 k³` seconds.
- 46, 53, 60 and 67 start the four LFOs: waveform, rate, beat division, amount, delay, sync.
- 91 to 122 modulation routes; 129 to 131 waveshaper drive, contour and level.
- 133 insert type; 134 insert on. In delay mode 141 is the beat division, 142 feedback and 143 the wet amount. Field 137 is the chorus delay, not the delay mix.
- 145 to 148 the two XY pads; 149 the knob.

## Fixtures and bank observations

References are user-owned NanoStudio 1.42 stereo PCM16 mixdowns at 44,100 Hz, with instrument/master gain 1, master effects disabled, and **Entire Song** plus **Render tail**. Each case is one velocity-110 note at 120 BPM with a two-second gate. The projects were cloned from the verified clean B14 fixtures, changing only Eden 1's preset selector: Global B uses `256 + zero-based preset index`, giving 307 for B51, 308 for B52, 309 for B53, 310 for B54, 311 for B55, and 315 for B59. NanoStudio displayed `B51.FM Zapper`, `B52.Congregation`, `B53.Unoffensive`, `B54.Gremlins`, `B55.Plucky Loop`, and `B59.Falling Down` when each fixture opened.

`GlobalB.bnk` SHA-256 is `b82084ffc5ac82565d5861113ee1216fd1a99a1a9bc34fd34ab68f853c26adbf`. The bank has 64 named 636-byte records after a 12-byte header, followed by an empty-slot record and sample-name table. Each preset record has a 32-byte name followed by 151 little-endian 32-bit fields. For these records, the filter envelope is fields 31 to 36 and the amplitude envelope is 39 to 44, each in the order attack, decay, sustain, release, amount, invert. That order is the page's own control order, checked against NanoStudio's edit page; an earlier version of this document had sustain and release the wrong way round. Native envelope seconds are calibrated values, not direct copies of source rates.

FM Zapper uses oscillator waveform IDs 24 and 22, mapped to native SawSoft and SawEven approximations, a 5.243 Hz sine pitch lane, and insert chorus. Its reference shows approximately 120-cent vibrato; the raw transpose/fine-tune fields are zero and the detune field is 0.11, so the native oscillators use a centered -5.5/+5.5-cent split rather than a shared flat offset. Falling Down uses noise for both oscillator IDs, a source inversion mark, and a 0.483443 Hz triangle lane routed into the filter. The native patches retain the source Send 2 defaults of 0.13 and 0.28 respectively, although the clean reference renders bypass mixer sends; both source performance pages route the knob independently to Send 1.

Congregation's source page displays Organ 4 at +12 semitones and Organ 2 at -12 semitones, filter off, and chorus enabled. Its approximately 11-cent measured tuning offset is centered as +1211/-1189 cents in the native octave-split oscillators. Unoffensive selects the factory Pad7 sample oscillator, a 24 dB low-pass with key tracking, and a 4.41 Hz random-step lane routed to filter-envelope amount; its chorus is disabled. Native Unoffensive uses original SawSoft/Sine3 synthesis rather than the source sample. Both source pages route the knob independently to Send 1. Congregation retains its source Send 1 default of 0.495; Unoffensive's source sends are zero.

Gremlins uses FM 2 at +22 semitones and VintSqr 3 at +16 semitones, a resonant 24 dB low-pass with key tracking, a beat-synced triangle lane routed to filter-envelope amount, and chorus. Its C4 reference confirms the transpositions with strong components near 655 and 928 Hz. Native Gremlins uses Sine3/SquareTriangle at +2200/+1600 cents. Plucky Loop selects the looped factory Pluck2 sample with a 24 dB low-pass, a zero-depth random-step lane, and no chorus. Native Plucky Loop uses original SawEven/Sine synthesis instead of the sample; its short zero-feedback stereo delay approximates the source sample's stereo width, not a source insert. Both source pages route the performance controls and knob like the other factory patches, and their sends are zero.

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
| Gremlins C2 | `79d79f78f90675ea0a07e10876640fc8a0cebb31e9b209145cb75c36960e5fc7` |
| Gremlins C3 | `71b2bfb198a00c89fb096b52df31f641ee284fc8190e684e03c64b4103ec7db6` |
| Gremlins C4 | `b620ee900d042a250af21a5e2b42617e68d2ab215bd04e5e3d3343155fa23440` |
| Gremlins C5 | `14e2373ca6ca71303a517a8e2ba763ce28cc48f8ed9a7ad1abdd42c71fb6f0bc` |
| Plucky Loop C2 | `535baf6c5259dabdb929bc1fcc830c505e5897ea7563ddb75ef538cc7acd8fda` |
| Plucky Loop C3 | `0c4dcf315429a2b449bb3c1d773e6850c51739248f758d4e6c8a74c66bbb6bf5` |
| Plucky Loop C4 | `667d0350746661c84001035492cc18e35ff5bc4c56640705f3ffc2db4fe7d919` |
| Plucky Loop C5 | `aa481ac665e4a2799126439f3b529f85a660905a348ff29a0912ff247a2818dd` |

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
cargo run -p evil-synth --example phase6_render -- \
  --preset gremlins \
  --output-dir target/factory-effects/native/gremlins \
  --dump-patch target/factory-effects/native/gremlins.json \
  --cases c2,c3,c4,c5
cargo run -p evil-synth --example phase6_render -- \
  --preset plucky-loop \
  --output-dir target/factory-effects/native/plucky-loop \
  --dump-patch target/factory-effects/native/plucky-loop.json \
  --cases c2,c3,c4,c5
python3 -I tools/calibrate_factory_effects.py
```

The renderer uses the built-in preset at 48 kHz, the shared stereo mixer, track/master gain 1, center pan, and no channel inserts or sends. Instrument delay remains enabled. Place the local captures at `target/factory-effects/references/{slug}-{label}.wav`, where `slug` is `fm-zapper`, `falling-down`, `congregation`, `unoffensive`, `gremlins`, or `plucky-loop` and `label` is `c2`, `c3`, `c4`, or `c5`; this flat reference layout intentionally differs from the per-preset native directories. `tools/calibrate_factory_effects.py` and its shared `calibrate_phase6_audio.py` helper require only NumPy and the standard library. Custom tail windows must begin at or after the two-second note gate. Use `--presets=fm-zapper,falling-down` (or another comma-separated subset) to compare only locally available captures; Falling Down's short gates are included only when that preset is selected.

References are linearly resampled per channel and averaged to mono for level/spectrum/envelope measurements; stereo difference is measured separately before averaging. The report includes checksums/source format, RMS, peaks, onset and active duration, spectral centroid and six bands, five time windows, release/early/late RMS, stereo difference, waveform correlation, and held/full-tail 10 ms RMS-envelope correlation and log-envelope RMSE. Full tails zero-pad the shorter file. Pitch estimates are omitted for Falling Down because its oscillators are noise, for Gremlins because its independently transposed components confound a single-fundamental estimate, and for Plucky Loop because its strong sub-octave content does the same. JSON contains basenames and measurements, not audio, timestamps, or absolute paths.

## Selected native synthesis

NanoStudio's B51/B52/B54 effects pages display **Chorus** for the second insert; B53's and B55's choruses are disabled. The native stereo-cross delays below are fixed-time approximations chosen by measured stereo width and tails, not decoded source delay settings or claims of tempo synchronization.

- **FM Zapper:** SawSoft/SawEven oscillators at -5.5/+5.5 cents, 120-cent key-reset 5.243 Hz sine vibrato, a resonant 1.8 kHz low-pass with 0.25-per-octave key tracking, calibrated amplitude/filter envelopes, and 500 ms stereo-cross delay at 0.57 feedback, 0.10 wet mix, 0.75 right-time ratio, and a six-second allocated tail. Gain 0.18 and pitch gain 0.635 per octave balance the four measured levels. The high-drive waveshaper and shared -11-cent candidates were rejected: one was too bright, while the other put both oscillators flat despite the centered source detune evidence.
- **Falling Down:** two deterministic noise oscillators, a non-inverted 75 ms attack/300 ms decay/0.20-sustain envelope, a resonant 2.8 kHz low-pass with 1.1-per-octave key tracking and a -2-octave key-reset triangle filter lane, plus 500 ms stereo-cross delay at 0.79 feedback, 0.35 wet mix, 0.50 right-time ratio, and a nine-second allocated tail. Gain 0.021 and pitch gain 0.20 per octave balance the measured pitches. The source inversion mark was not copied blindly: short-gate references showed that the shared native inversion produced large level swings and a release swell that the source does not have. The selected non-inverted envelope matches the 50 ms and two-second C4 levels, while longer short gates remain too loud.
- **Congregation:** two SawEven oscillators at +1211/-1189 cents approximate the source's bright octave-split organs. A 3 ms attack, 400 ms decay, 0.75 sustain and 5 ms release match the abrupt dry note-off. A 47 ms stereo-cross delay at the maximum 0.95 feedback, 0.19 wet mix and 0.75 right-time ratio approximates the dense measured tail. Gain 0.84 and low-note-favoring pitch gain 0.60 per octave balance C2–C5. The native 20 kHz low-pass and zero-depth random-step lane keep the performance routes valid with negligible change to the calibrated neutral render; XY2 Y changes LFO rate but is audible only after XY2 X introduces modulation depth. The source filter itself is off.
- **Unoffensive:** SawSoft/Sine3 oscillators replace the source Pad7 sample with original synthesis. A 20 ms attack, 500 ms decay, 0.75 sustain and 5.5-second linear release approximate the held note and long decay. A fixed 3 kHz resonant low-pass avoids the release swell produced by a decreasing native filter envelope; a 4.41 Hz key-reset random-step lane adds 0.2-octave filter movement. A zero-feedback 20 ms stereo-cross delay at 0.10 wet mix approximates stereo width without extending the tail. Gain 0.743 and pitch gain 0.40 per octave balance the measured levels under the renderer's per-note gain cap.
- **Gremlins:** Sine3 at +2200 cents and SquareTriangle at +1600 cents approximate the source's FM 2/VintSqr 3 transpositions. A 20 ms attack, 280 ms decay, 0.75 sustain and 4.5-second release drive a resonant 1.25 kHz low-pass with full key tracking and a 0.5-beat triangle filter lane. A 47 ms stereo-cross delay at 0.85 feedback, 0.15 wet mix and 0.73 right-time ratio approximates the chorus and dense tail while bounding chromatic resonances. Gain 0.32 and pitch gain 0.185 per octave balance C2–C5; the native delay is not the source chorus circuit.
- **Plucky Loop:** SawEven at -1200 cents plus a fundamental Sine replace the looped Pluck2 sample with original synthesis. A 500 ms decay, 0.75 sustain and 4.5-second linear release approximate the loop and tail. A resonant 1.8 kHz low-pass with 0.75-per-octave key tracking balances the measured spectra. A zero-feedback 20 ms stereo-cross delay at 0.10 wet mix approximates the source sample's stereo width without the strong combing of higher-wet candidates; the source chorus is disabled. Gain 0.65 and pitch gain 0.10 per octave balance the four levels. XY2 Y changes LFO rate but depends on XY2 X introducing modulation depth. No Pluck2 audio is embedded or copied.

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
| Gremlins | C2 | 0.112089 (0.108377) | 274 (275) | 0.7914 | 6.486 (8.337) |
| Gremlins | C3 | 0.098569 (0.106893) | 503 (521) | 0.8019 | 6.489 (8.183) |
| Gremlins | C4 | 0.087866 (0.087874) | 973 (1,034) | 0.8427 | 6.573 (8.042) |
| Gremlins | C5 | 0.081100 (0.070685) | 1,866 (1,928) | 0.8547 | 6.673 (7.974) |
| Plucky Loop | C2 | 0.228259 (0.262577) | 611 (603) | 0.8136 | 6.491 (8.465) |
| Plucky Loop | C3 | 0.233703 (0.285313) | 1,032 (856) | 0.8688 | 6.493 (8.282) |
| Plucky Loop | C4 | 0.218711 (0.239638) | 1,703 (1,731) | 0.9090 | 6.492 (8.305) |
| Plucky Loop | C5 | 0.234154 (0.211104) | 2,870 (2,448) | 0.9134 | 6.495 (8.289) |

FM Zapper's centroid error is within approximately 6% at every pitch, and C4's active duration is within 0.32 seconds. Falling Down's C4 held RMS is within 7% and its C5 centroid is effectively equal; C3's level and spectrum remain explicit outliers. Congregation's held RMS is within 10% at every pitch, with 0.9726–0.9799 full-tail correlations and C4 active duration within 0.01 seconds. Unoffensive's C3/C4/C5 held RMS is within 5%, C2 remains 11% low, and full-tail correlations are 0.7803–0.8521. Gremlins' centroid error is within 6% at every pitch, held RMS is within 15%, and full-tail correlations are 0.7914–0.8547. Plucky Loop's centroid error is within 21%, held RMS is within 18%, and full-tail correlations are 0.8136–0.9134. These are calibrated original-synthesis approximations, not sample equivalence.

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

Gremlins' C3 held RMS is 8% low and C5 is 15% high. Its native active durations are 1.30–1.85 seconds short, early/late tail windows are loud, and stereo difference is substantially below the source at every pitch. The source's independently transposed wavetables, exact detuning, filter-envelope modulation and chorus remain approximations. The native 0.5-beat LFO follows project tempo, with deterministic 90/180 BPM and XY2 boundary tests, but only the 120 BPM neutral reference is measured.

Plucky Loop's C2/C3/C4 held RMS is 13%/18%/9% low and C5 is 11% high. Its linear release ends about 1.8–2.0 seconds early; early and late tail windows are loud, while the C2/C3/C5 release windows are quiet. C3 and C5 centroids are 21% and 17% high. The native oscillators cannot reproduce the looped sample's exact sub-octave/harmonic structure, non-linear release, or stereo spectrum. The zero-feedback delay is a stereo approximation, not a claim that the source chorus was enabled. No Pluck2 sample audio is embedded or copied.

Chromatic wet/dry regression renders cover every MIDI pitch from 60 through 75 at velocity 110. Gremlins stays within -0.64/+1.48 dB of its dry held level, within 2.55 dB L/R balance, and at or below 0.216 peak; Plucky Loop stays within -0.59/+0.61 dB and within 1.20 dB L/R balance. Regression bounds are automated in `new_factory_delays_avoid_chromatic_level_and_pan_spikes`. These checks reject the earlier high-wet candidates' resonant level spikes and combing; chords and pitch bends remain unmeasured against NanoStudio.

The long references cover C2–C5 at velocity 110, two-second gates, and 120 BPM; additional Falling Down C4 references cover 50/125/250 ms gates. Other pitches, velocities, gates, performance gestures, and tempo-dependent behavior remain unverified.

## Additional original-synthesis SFX and hard-sync presets (2026-12-24)

Eight additional factory presets bring the remaining unported Eden-inspired SFX and single-slave hard-sync voices into `evil-synth` as original deterministic synthesis (zero embedded samples, not claimed sample-equivalent to NanoStudio):

- **`wah-sync` (Wah Sync):** mono single-slave hard-synced saw (`ratio: 2.35`, `dc_block_hz: 16.0`, no unsynced master bleed), resonant 1.55 kHz 12 dB/oct low-pass, beat-synced random-step sync/filter modulation plus slow 0.17 Hz filter drift, and short zero-feedback stereo widening.
- **`restrain-order` (Restrain Order):** `Ring` modulator pair (`SquareTriangle` / `SawOdd`), beat-synced square pitch jump and sine filter sweep, waveshaper drive, and tempo-synced stereo cross-delay.
- **`random-cue` (Random Cue):** mono long-glide (`0.45 s`) dual saw with key-reset random-step pitch jumps, free-running 2.88 Hz filter / 1 Hz pitch sines, and stereo cross-delay.
- **`space-birdies` (Space Birdies):** `Ring2` (fixed-keyboard Osc B) at +2200/+1600 cents with auxiliary pitch/filter envelope, key-reset random-step pitch modulation, and stereo cross-delay.
- **`seventies-sci-fi` (70s Sci-Fi):** `Ring2` metallic console pair (`FmCrystal` / `Pulse30`) with falling auxiliary pitch sweep, 8.82 Hz vibrato, and resonant short stereo feedback delay.
- **`gasping` (Gasping):** filtered noise + sub-octave `SawSoft` through a resonant 1.35 kHz band-pass, beat-synced sine filter sweep, waveshaper drive, and short stereo delay.
- **`ringleader` (Ringleader):** mono glide (`0.18 s`) octave-split `Ring` voice (`Saw` / `Square`), fade-in 8.58 Hz vibrato, beat-synced triangle filter modulation, and stereo cross-delay.
- **`droid-riser` (Droid Riser):** resonant 24 dB/oct filtered white noise (`Waveform::Noise`, zero pitched oscillator) with a 2.2 s upward filter sweep, 1-beat `SawUp` amplitude and filter-cutoff pumping LFOs, and tempo-synced stereo cross-delay.

`sync-up` (Sync Up) was also updated to a single-slave hard-synced saw (`ratio: 8.5`, `dc_block_hz: 15.0`) so it no longer sums an unsynced master square wave alongside the synced voice. All nine entries pass deterministic multi-pitch, headroom, 44.1 kHz, JSON round-trip, and performance-patchbay corner tests in `crates/evil-synth/src/presets.rs`; per-preset multi-pitch reference captures against NanoStudio WAV exports remain unmeasured.

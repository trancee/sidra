# Close the 6581 filter fit's FC- and mode-structured residual

Type: slice
Status: claimed
Label: needs-triage
Milestone: M5
Blocked by: [92-m5-fit-filter-stopband-resonance.md](92-m5-fit-filter-stopband-resonance.md)

## What

The filter stage sits at ~0.70 log_psd_db against the 0.6 target, so its values stay placeholders at runtime. Issue 92 showed the error is structured by cutoff and mode, not resonance (removing the per-(mode, FC) mean residual drops the loss to 0.461), and that no die-resistor or simple leak path closes it:

- **LP stopband at FC ≤ 512.** The largest block (0.16). Above ~13 kHz the oracle floors about 65–70 dB below the passband while sidra keeps falling.
- **HP/BP level at high FC.** +1.5 / +0.9 dB at FC 2047.
- **Resonance 14–15.** Shape error rises in every mode; LP f0 runs 10–14 % low at FC 384–896.

Candidates: the VCR's FC dependence (the cutoff curve's shape rather than its scale), integrator op-amp bandwidth, or a stopband feedthrough that depends on FC. Prototype data and tools: branch `proto/92-filter-shape`.

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `filter` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [ ] Any model change is covered by a test at an agreed seam, and its parameters are recoverable from a synthetic truth.
- [ ] dac_dc stays met and distortion stays at or above 18.5 snr_db.

## Progress

Prototype data and tools: branch `proto/95-filter` (`prototype/95-filter/`, `prototype/95-filter/probes/`, `xtask/examples/{refit95,shape95}.rs`).

**Adopted: VCR mobility degradation (θ) and fitted leaks.** The coherent transfer ratio showed the oracle's cutoff curve bends away from sidra's at both ends of FC: about 11 % lower at FC 256–512 and 8–11 % lower at FC 2047. Dividing the VCR current by `1 + θ·Vov` and freeing the BP/LP leak resistors takes the filter-only refit from 0.7015 to 0.633 (θ ≈ 0.089, bp_leak ×1.13, lp_leak ×0.81). The filter's values stay placeholders at runtime because the target is still missed.

- **Full fit:**
  - filter 0.735 → **0.647** (θ 0.0859, bp_leak 1329.75 kΩ, lp_leak 750.96 kΩ);
  - dac_dc 41.19 (met), so its level values now apply at runtime;
  - distortion 23.55 → **24.70**.
- **Distortion basin:** the distortion Nelder–Mead is start-sensitive. New filter + new levels fell to 16.7 from the fitted start but reach 24.70 from the pre-fit amp/vol-amp/ext-in/voice-zero start, so the stage now keeps the better of the two starts.
- **Joint, not staged:** fitting the first 10 parameters and then θ + leaks drives θ to 0 on the real captures (0.676: the leaks alone). θ is only found jointly. The cost is that the voices' range is now loosely identified: a synthetic truth of 1.7 comes back at about 2.0–2.2, so that recovery test checks it within ±0.8.
- Recovery: from a synthetic truth, θ is recovered within the seed's basin (truth 0.13, seed 0.0885). From truths of 0.05 or 0.2, the 13-parameter Nelder–Mead stalls in a θ↔kp/n valley at a 0.05–0.1 loss, though θ alone is sharply identifiable.

**Ruled out:**
- integrator output resistance (refit 0.701);
- a free `ut`;
- the HP summer's resistors on top of the leaks (0.631);
- quantisation: the oracle's floor is 13–17 dB above the 16-bit level;
- an integrator amp time constant: no gain at 0.2 µs, worse beyond.

**Still open (0.647 vs 0.6):**
- About 0.06 is the oracle's LP stopband floor at FC ≤ 256, which is incoherent with the input (coherence 0.2–0.6), so a linear model cannot reproduce it.
- HP/BP at FC ≥ 1664 is up to +1 dB.
- The RES 14–15 shape is still wrong in every mode.

**Ruled out: the log-PSD floor (branch `proto/95-floor`, `xtask/examples/floor95.rs`).** The fit floors each series 100 dB below its own peak; T2's LSD (spec §4.3) uses 80 dB below the reference's peak. With the shipped values, the 80 dB floor (still each series' own peak) lowers the filter loss by only about 0.03, so 0.647 would become about 0.62, which still misses 0.6. Anchoring both series to the reference's peak, as T2 does literally, breaks the comparison (8–11 dB) because the fit compares series at different scales before it removes the offset.

**Parked.** Issue 39's gate needs `fit --check` to pass (the losses reproduce), not the target met; the T2 known list is what blocks M5.

### Reopened from 115 (Result 2)

Issue 115's filter-share diagnosis (its "Result 2") traces about 83 % of the filter's T2 lsd excess to LP at res 12–15, FC 128–1023. The reference's resonant corner rises with signal level more strongly than sidra's: at FC 256 / res 15, from sustain 2 to F it goes ×2.8 against ×1.7. The FC curve agrees at res 0–8. Next (decided): prototype the VCR's large-signal shape (θ, n, gate divider) against that level probe, with no refit, on `proto/95-vcr-level`.

### Result: no-refit VCR sweep (`proto/95-vcr-level`)

`vsweep.sh` reruns sidra on the 115 level probe (noise, LP, res 15, FC 256 and 640, sustain 2/6/F) with one parameter changed and compares H with the cached reSIDfp run. Metric: how far the −3 dB corner at FC 256 rises from sustain 2 to sustain F.

| variant | corner ×(F/2), FC 256 |
|---|---|
| reSIDfp | 2.80 (586 → 1641 Hz) |
| sidra as shipped | 1.71 (762 → 1301) |
| θ 0 / 0.25 | 1.75 / 1.59 |
| ut 0.035 / 0.02 | 1.67 / 1.72 |
| gate vin weight 0.535 / 0.565 (shipped 0.55) | 1.72 / 1.60 |

- n (and the gate weight beyond ±0.015) moves the whole FC curve by octaves. Both are coupled to vt/kp and to the fitted FC curve, so neither is a free knob.
- No existing VCR parameter yields the reference's level sensitivity. sidra's resonant corner is capped at about ×1.6–1.75 over this level range, so the model lacks a mechanism rather than having a mistuned value. A refit of the present parameters cannot close it, which is consistent with the parked 0.647.
- At low level, sidra's res-15 corner is the *higher* one (762 against 586 Hz). The reference's resonance barely lifts the corner at small swings and strongly at large ones.

### Result: black-box characterisation round (`proto/95-vcr-level`, `corner.py`, `vsweep2.sh`)

- **Probe 1** (noise, LP, res 0, sustain F/8/4/2/1 × FC 64–1536):
  - At full level the corners agree within about ±15 % from FC 240 up. Below FC 256, sidra's corner is 20–40 % high: 633 against 480 Hz at FC 256, and 492 against 375 Hz at FC 64.
  - Output DC is unaffected by the filter in both chips, so this is not a DC operating-point shift.
- **Probe 2** (FC 240–544 in steps of 16, sustain F and 1): the reference's sustain-1 corners jump between neighbouring FC steps (305 / 3141 / 434 / 3703 Hz). That is an output-floor artefact, so reference data below about sustain 2 is unusable for small-signal fitting.
- **vt** 0.50 / 0.48 shifts the whole FC curve up and leaves the level dependence unchanged.
- **Level dependence** (corner ×, sustain 2 → F, FC 256):

  | | reSIDfp | sidra |
  |---|---|---|
  | res 0 | ×1.47 | ×1.31 |
  | res 8 | ×1.93 | ×1.46 |
  | res 15 | ×2.80 | ×1.71 |

  The gap grows with resonance, so the missing mechanism couples resonance (BP swing) to the effective integrator conductance more strongly than the shipped VCR does. No VCR parameter (θ, n, ut, vt, gate weight) reproduces it (see the sweep above).
- **Verdict:** the mechanism is not identified within the present structure. The next candidates (resonance-path gain into the HP summer depending on level, or a different VCR drain/source treatment) need a structural prototype and a refit, and black-box data cannot discriminate them further without new stimulus types.

### Result: structural candidates (`proto/95-vcr-level`, `filter.rs` `SNAKE_*`, `tunes.sh`)

- **A level-dependent resonance gain is ruled out without a build.** At FC 256 / res 15 both chips peak at about 6 dB (same Q), but the corners differ (1641 against 1301 Hz). Resonance gain changes Q, not f0, so the gap is in the integrators' conductance.
- **A fixed-gate "snake" transistor in place of the linear leak.**
  - It is an EKV device with the VCR's `ut`/table, its pinch-off a fixed Δ above the filter amp's centre. Its small-signal conductance at the centre is scaled to equal the leak's (gain 1).
  - On the level probe (FC 256, res 15, corner at sustain F / 6 / 2; reSIDfp is 1641 / 727 / 586 Hz):

    | Δ | corners (Hz) | rise |
    |---|---|---|
    | shipped | 1301 / 844 / 762 | ×1.71 |
    | 0.3 | 1652 / 680 / 199 | (collapses at low level) |
    | **0.6** | **1477 / 727 / 562** | **×2.63** |
    | 1.0 | 1418 / 785 / 656 | ×2.16 |
    | ≤ 0 | (weak inversion: runaway) | |

  - FC 640 is barely affected, as expected where the VCR dominates.
- **Tunes** (Δ 0.6, gain 1, no refit; the 40 filtered subtunes, sidra-only rerun against the cached reSIDfp renders, from 1 s):
  - Mean lsd falls from 2.586 to 2.399. 29 subtunes improve by more than 0.05 dB and 4 worsen.
  - Large gains: Wizball #5 4.63 → 3.59; Last Ninja 3 #2 3.95 → 3.30 (snr +2.3); Hawkeye #7–#12 by 0.3–0.5; Wizball #4 snr 6.3 → 10.3.
  - Worse: Last Ninja #9 1.94 → 2.66 (snr −0.7), and Miami Vice #1, Wizball #9 and Last Ninja 3 #7 by under 0.1.
- **Verdict:** the missing mechanism is a fixed-gate parallel conductance that grows with signal swing. It goes into a slice, with a refit, since the fitted parameters were co-fitted with the linear leak.

## Slice: the snake (decisions)

- The linear integrator leaks are replaced by fixed-gate snake transistors. The fitted value becomes the snake's small-signal conductance at the filter amp's centre.
- The pinch-off offset Δ is a fixed `placeholder` of 0.6 V (`snake_pinch`), not fitted.
- The filter is refit on the branch (`cargo xtask fit`); the `filter_high_res_max` guard must hold.
- Test seam: `Sid`. Noise through LP at res 15 / FC 256: the −3 dB corner at sustain F is at least ×2.3 the corner at sustain 2 (reSIDfp ×2.8, shipped ×1.71).
- `verification/t2-known.toml`: entries that now pass are removed, and new failures are listed under this issue.
- `bp_leak`/`lp_leak` are renamed `bp_snake`/`lp_snake`. Spec §3.10 and GLOSSARY are amended.

## Progress: the snake slice (`feat/95-snake`)

- Red → green at the `Sid` seam: the corner-rise test failed with the linear leak (782 → 1293 Hz, ×1.65) and passes with the snake; the other filter tests stay green.
- Snakes are wired in `Die::integrate`; their EKV current scale and pinch-off voltage are precomputed from the fitted small-signal resistance.
- The refit (`cargo xtask fit`) is running; gates and `verify t2` follow.

### Result: the refit regresses tunes (`feat/95-snake`)

- Snake implemented; with main's fitted values it reproduces the prototype exactly (40 filtered subtunes, mean lsd 2.586 → 2.399, 29 better, 4 worse).
- `cargo xtask fit` with the snake: filter loss 1.185 (shipped leak 0.993; snake on main's values 1.082), LP res 12–15 1.466 (guard 1.740 holds). It moved `VOICE_RESISTOR` 340 → 698, `FC_VOLTS` 6.41 → 5.34 and `MODE_RESISTOR` 1077 → 429.
- Tunes on the refit: mean lsd 3.187, 5 better, 32 worse, SNR down about 5 dB.
- Cause: the filter stimulus plays voice 1 noise at full sustain only, so the fit loss cannot see the snake's level dependence and trades it for loud-signal gains.

### Decisions: level-stepped filter stimulus

- User chose to add level steps to the filter stimulus, recapture and refit.
- 6581 only: voice 1 noise at sustain 2 and 8 into LP and BP, resonance 0/8/12/15, FC 64/128/256/384/512/768/1024/1536, 20 ms per setting (40 ms under FC 256).
- No extra weight; the existing resonance 12–15 weighting applies.
- The `filter_high_res_max` guard keeps scoring the full-level segments only, so its 1.740 baseline is unchanged.
- Test seams: the 6581 filter stimulus steps the sustain (the 8580's does not); `high_resonance_loss` ignores the level-stepped segments.

### Result: the level-stepped refit trips the guard; snake ships on main's values

- Level-stepped refit: filter loss 1.166 at its stage, 1.387 on the second filter pass, 1.807 shipped; LP res 12–15 2.598 trips `filter_high_res_max` (1.740), so the fit restored `fitted.rs`.
- Snake on main's fitted values under the new loss: filter 1.478, LP res 12–15 1.376 (guard holds); tunes 2.586 → 2.399.
- User chose to ship the snake on main's fitted values, re-recorded by a new `cargo xtask fit --score --record`: scores the compiled parameters, checks the guard, keeps the values and the recorded at-stage losses, and refuses a met/missed change. The header notes the file was re-scored, not refitted.
- Remaining M5 blocker: `cargo xtask fit --check` fails, since a refit reaches different at-stage losses and its shipped result trips the guard. The chain is unstable: the second filter pass restarts from `FILTER_SEED` and the dac_dc/distortion stages drag it back.

### Merged: the snake (#88)

- Snake transistors replace the 6581 integrator leaks, on main's fitted values; level-stepped 6581 filter stimulus; full-level-only guard; `fit --score --record`.
- T2: Hawkeye #3/#6, Last Ninja #1 and Last Ninja 3 #1 now pass (removed from the known list); Cybernoid #2 added under this issue (lsd 3.45 against 3.36). 59 known entries remain; medians snr 17.88 dB, lsd 2.50 dB.
- Open on this issue: `cargo xtask fit --check` fails (unstable refit chain, guard tripped by a refit with the snake).

## Diagnosis: the unstable refit chain (started)

- User chose to stabilise the fit chain so a refit with the snake holds the guard and `fit --check` passes.
- Leads from the refit logs: the second filter pass ends worse than the first (1.387 vs 1.166) because it restarts from `FILTER_SEED` and nothing keeps the better result. The filter loss also drifts by 0.42 after the filter's last pass (1.387 → 1.807 shipped), against 0.004 with the full-sustain-only stimulus. Suspect: the level-stepped segments are sensitive to the DC operating point (mixer centre, voice zero) the last dac_dc pass moves.

### Findings: why the refit chain is unstable (`proto/95-chain`)

- **The level-step segments score the oracle's numeric noise.** On the committed values they score 5.10 log_psd_db against 1.08 at full level, and no parameter moves them much. Per segment the level matches (±1.5 dB at every sustain); the error is the quiet LP's stopband above ~4 kHz, where reSIDfp flattens into a floor and sidra keeps rolling off.
  - Rounding sidra's output to the oracle's 16-bit integers removes 0.9 dB of it (steps 5.10 → 4.22).
  - The rest is a level-independent floor in reSIDfp's filter path: present at envelope 0 and with no waveform at all, about −80 dB relative to the filter references' peak (silent: median −79, p90 −77); sidra's rounded floor sits near −89. The direct path matches within 0.5 dB at every level, including the envelope-0 bleed, so this is the oracle's arithmetic, not a chip mechanism.
  - `log_psd_db` floors each series at `FLOOR` = 1e-10 (−100 dB) of its peak, below the oracle's floor. With the committed values: FLOOR 1e-8 → all 1.131, full 1.025, steps 2.564, high-res 1.257; 1e-7 → 1.070 / 1.000 / 1.739 / 1.189; 1e-6 → 0.991 / 0.957 / 1.389 / 1.137. From 1e-7, rounding no longer matters.
- **The snake makes the filter loss sensitive to the DC operating point**, which dac_dc refits after the filter's last pass. On the committed values: mixer centre ±0.1 V → full 1.16–1.21, high-res up to 1.69; ±0.3 V → high-res 2.43–2.66; voice zero +0.3 V → high-res 2.16. With the linear leak the drift from the filter's stage to shipped was 0.004; with the snake and level steps it was 0.42.
- **The second filter pass restarts from `FILTER_SEED`** and nothing keeps the better pass (1.166 → 1.387).
- A full-level response error remains, unrelated to levels: LP res 0 FC 256 passes ~19 dB more above 250 Hz in reSIDfp (the corner rises with level more at res 0 than the snake gives).

### Decisions: stabilising the refit chain (user, round after the findings)

1. `log_psd_db`'s `FLOOR` rises from 1e-10 to 1e-7 (−70 dB of each series' peak), above reSIDfp's numeric floor (−77..−80 dB).
2. The chain ends its filter/dac_dc alternation with a filter pass after the last dac_dc, so the shipped filter values are fitted at the shipped DC point.
3. Every filter pass starts Nelder–Mead from whichever of `FILTER_SEED` and the candidate's current values scores lower; the search keeps its best vertex, so a pass never ships worse than it started.
4. Acceptance: the refit holds the guard, `verify t2` passes with no new known entries (entries that now pass are removed), and `fit --check` passes.
5. Guard (gate change, approved): `filter_high_res_max` is re-derived by re-scoring main's pre-issue-108 `fitted.rs` on that tree with only `FLOOR` patched to 1e-7.
6. Test seams: `log_psd_db` (content below −70 dB doesn't count), `run_chain` (order), `fit_stage(Filter)` (start point).

### Result: stabilised-chain refit (`feat/95-chain`, not shipped)

FLOOR 1e-7, a final filter pass after the last dac_dc, and filter passes starting from the better of seed and candidate. Guard re-derived at 1.496 (main's pre-108 `fitted.rs` at the new floor; 1.73999 at the old one).

- The chain is stable: filter 0.987 at its stage and 0.982 shipped (it was 0.988 → 1.478). High-res 1.194 against 1.496. dac_dc 41.39 and env_dac 0.038 met; distortion 7.77 shipped (22.40 at its stage).
- **T2 regresses, so the refit doesn't ship (decision 4).** Medians snr 16.87 / lsd 2.46 (they were 17.88 / 2.50). Hawkeye #7–#9 now pass. 14 subtunes newly fail, mostly on `env_act_max_db` (+0.5–1 dB): Cybernoid #1, Green_Beret #1, Hawkeye #1/#2/#3/#6, Ikari_Union #1, Last_Ninja #1, Last_Ninja_3 #1/#3/#4/#8, Sanxion #1, Wizball #7.
- `the_6581_resonant_cutoff_rises_with_the_signal_level` fails: the RES 15 FC 256 corner goes 661 → 1503 Hz (×2.27 < 2.3; main 571 → 1503, ×2.63; reSIDfp 586 → 1641). The −70 dB floor is relative to the peak across all blocks, so the quiet level steps keep less spectral range.
- Suspected cause of the envelope regression: `log_psd_db` removes one level offset across all blocks, so the filter stage can't see the filtered/direct balance; per-voice stems scaled by the mix gain expose it. Unverified.

### Diagnosis: the T2 envelope regression is the filtered/direct balance (`proto/95-balance`)

A 220 Hz triangle on voice 1, re-gated at sustain F, 8 and 2, routed direct and through LP/BP/HP at several cutoffs and resonances. Levels are AC dB relative to the full-level direct segment; columns are sidra minus oracle.

| route (sustain F) | main | stabilised refit |
|---|---|---|
| LP r0 fc2047 / 1024 / 512 / 256 | −1.4 / −1.3 / −0.7 / −1.1 | −5.8 / −5.5 / −5.0 / −4.9 |
| LP r15 fc256 | −1.5 | −5.7 |
| BP r0 / r8 fc256 | +1.4 / +1.4 | −3.6 / −3.4 |
| HP r0 fc64 | −1.2 | −4.6 |

- The refit made the filtered path about 4 dB quieter against the direct path, the same at sustain 8 and 2. The per-voice stems, scaled by the mix's gain, show it as envelope error.
- Cause: `log_psd_db` removes one level offset across all blocks, and the filter stimulus routes every segment through the filter, so the filter loss can't see the filtered level against the direct one. main's −1.2 dB was not constrained either.
- A floor relative to each block's own peak was ruled out analytically: at −70 dB of a sustain-2 segment (about −17 dB) it sits about 87 dB under the global peak, beneath reSIDfp's numeric floor (−77..−80 dB) again.
- Separately, and already on main: the direct path at sustain 8 and 2 is 2.1 dB quieter than the oracle's (oracle −5.60 and −17.01 dB, the ideal envelope ratio; main −7.75 and −19.10). env_dac's release-level metric doesn't catch it.

### Decisions: pinning the filtered/direct balance (user)

1. The 6581 filter stimulus gains direct-path segments (the same voice and level, routed past the filter) at every sustain of its level steps. The loss's single shared offset then anchors the filtered levels to the direct ones; no new loss term. This needs a re-capture (the stimulus hash changes).
2. `FLOOR` stays 1e-7, relative to the peak across all blocks.
3. The quiet direct-path gap is filed as issue 116.
4. A sidra-sid behaviour test pins the balance: the full-level LP passband (FC 2047, res 0) sits within 1.5 dB of reSIDfp's −3.3 dB against the direct path (`proto/95-balance`).

### Correction: the balance probe read the board's settling (`proto/95-balance`, `proto95_settled.rs`)

The first probe measured 12 000 cycles after each gate, while the board's DC-blocking high-pass still settled from the gate's DC step; that decay counted as AC power on both sides. Measured settled (200 000 cycles on), over whole periods (frequency word 0x1000, 3 × 4096 cycles), with a fresh chip per route:

| open LP r0 FC 2047 vs direct, sustain F | dB |
|---|---|
| reSIDfp | −2.57 |
| main's parameters | −1.71 |
| rejected refit | −5.15 |

Settled, with the first probe's sequence, main's filtered path sits about 1–4 dB loud (BP r0 fc256 +3.8) and the rejected refit's about 2 dB quiet; the quiet direct levels match reSIDfp within 0.2 dB (issue 116 is the artifact, resolved). The decisions stand: the loss could not see the balance either way. The Q4 test (`the_6581s_open_low_pass_sits_3_db_under_the_direct_path`) measures this way and holds −2.57 ± 1.5 dB (main −1.71 passes, the rejected refit fails).

## Progress: the balance slice (`feat/95-balance`)

- [x] Direct segments carry a quarter of each sustain level's weight in the filter loss (`the_filter_loss_weighs_the_filtered_level_against_the_direct_one`, `each_sustain_levels_direct_segments_carry_a_quarter_of_its_weight`; a global share gives 2.822 and fails it).
- [x] The 6581 filter stimulus plays voice 1 direct at full level and after each sustain level's sweeps (`the_6581_filter_sweep_runs_voice_1_direct_at_each_sustain_level`).
- [x] Balance test in sidra-sid, red on the rejected parameters (−5.15).
- [x] Re-capture, refit (not shipped, see below).
- [ ] Gates, `verify t2`, PR.

### Result: balance-anchored refit (`feat/95-balance`, not shipped)

Shipped losses: filter 0.864 (0.872/0.871/0.872 at its three passes: stable), high-res guard 1.433 ≤ 1.496, dac_dc 41.51, env_dac 0.037, distortion 6.41 (25.91 at its stage; main 7.57). The balance test passes.

- `verify t2`: medians snr 17.64 / lsd 2.48 (main 17.88 / 2.50). Cybernoid #2, Green_Beret #10, Last_Ninja_2 #2 and Platoon #2 now pass. New failures (7, was 14): Cybernoid #1 lsd 2.78 > 2.76, Green_Beret #1 lsd 1.89 > 1.87, Hawkeye #3 lsd 2.98 > 2.70, Hawkeye #6 lsd 2.97 > 2.77, Ikari_Union #1 lsd 3.05 > 3.02, Last_Ninja #1 lsd 2.45 > 2.41, Wizball #7 env_act_max 1.47 > 1.37.
- sidra-sid filter shape tests fail: `the_6581_cutoff_flattens_at_the_top_of_its_range` (peak 15.6 kHz at fc 1792, 19.2 kHz at 2047; reSIDfp 15.6 at both), `the_6581_resonance_rises_more_at_high_cutoffs` (rise 10.99 → 11.95 dB, reSIDfp 10.1 → 13.3), `the_6581_resonant_cutoff_rises_with_the_signal_level` (812 → 1383 Hz, ×1.7 < ×2.3).
- Moves: filter amp centre 6.18 → 3.96 V, VCR vt 0.526 → 0.508, kp 7.9e-5 → 8.9e-5, n 0.704 → 0.668; resonance and snake terms shifted.

### Diagnosis: the refit inherits the previous `fitted.rs`'s basin (`proto/95-shape`, `proto95_shape.rs`)

Filter loss by segment group (each group's own offset):

| group | main | 1st refit | balance refit |
|---|---|---|---|
| all | 1.130 | 1.138 | 0.864 |
| voices 2+3 filtered (`res_filt 7`) | 2.290 | 1.618 | 0.970 |
| sustain F filtered + direct | 0.935 | 0.979 | 0.712 |
| full v1 LP r12–15 | 1.126 | 1.025 | 1.247 |
| full v1 HP r12–15 | 0.781 | 0.737 | 0.897 |
| full v1 fc ≥ 1792 | 0.699 | 0.744 | 0.744 |
| level 2 filtered | 3.504 | 3.466 | 3.924 |

Transplants of the balance refit's constants onto main's `fitted.rs`:

- DC/distortion set (ENV_DAC, ENV_LEAK, VOICE_DC, OUTPUT_GAIN, MODE_RESISTOR, MIXER, VOL_AMP, EXT_IN, VOICE_VOLTS): all 0.966, voices 2+3 0.956; shape tests pass except the level rise (×2.2).
- VOICE_RESISTOR, RES_FEEDBACK, FILTER_AMP only: all **0.853**, below the refit's 0.864, with main's VCR and FC curve; cutoff flattening and resonance rise pass, level rise ×2.2.
- VCR alone or FC_DAC+FC_VOLTS alone: 7.8 / 6.3 (they only fit together); snakes alone 1.065.
- Both sets together: 0.967, LP r12–15 1.73 (over the guard): the sets are coupled.
- FILTER_AMP's fitted centre is unused (`registry.rs` takes the mixer amp's).

Cause (corrected): not the start. `Candidate::initial` resets every fitted value (the die to `DIE_6581_PREFIT`, env DAC, leak, voice DC, combined, voice volts), so a refit is independent of `fitted.rs` and refitting from main's file reproduces the balance refit. Main's VCR and cutoff curve with the refit's voice resistor, resonance feedback and filter amp score 0.853 under the new loss, below the 0.864 the refit ships: the filter pass's Nelder–Mead (200 iterations from `FILTER_SEED` or the current candidate) stops in a worse local minimum that breaks the cutoff-flattening and resonance-rise shapes.

### Result: seeded refit (`feat/95-balance` `27ff7e8`, not shipped)

`FILTER_SEED` moved into the shape-holding basin: main's VCR, cutoff curve and snakes with the balance refit's filter amp, voice resistor and resonance feedback. Refit: filter 0.767/0.760/0.768 at its passes, shipped 0.759; high-res guard 1.111 ≤ 1.496; dac_dc 41.45, env_dac 0.038, distortion 8.81 (23.8 at its stage). All sidra-sid tests pass, including the three shape tests, the balance test and the level-rise test. `fit --score --check` passes.

- `verify t2`: medians snr 17.31 / lsd 2.41. Nine known entries now pass (Cybernoid #2, Green_Beret #10, Hawkeye #7, #8, #9, #10, #12, Platoon #2, Sanxion #2). **One new failure: Wizball #7** (vsid replay), env_act_max 1.58 > 1.37 (main passes).

### Diagnosis: Wizball #7 exposes the mixer's input-count gain (`proto/95-shape` `74d7fda`)

Wizball #7 routes voice 3 (pulse, 166 Hz) into LP r15 with fc sliding 320–900; voices 1 and 2 play direct. Per-stem level vs the reSIDfp reference, no gain: main v1 +1.86, v2 +1.84, v3 +1.58 dB; seed +1.78, +1.76, −0.03. The fit oracle reproduces it on the vsid stream (`proto95_wizdump.rs`, each voice solo): v3 vs v1 main −0.19, seed −1.72 (T2 −0.28, −1.81).

Variants of that replay (seed):

- fc held, resonance 0, fc doubled, gate held, AD 0, other waveforms or frequencies ÷4/÷16: no change to v3 (≤ 0.2 dB).
- v3 unfiltered: at the steady direct level (−80.2 dB model/oracle) under both parameter sets. The seed's filtered v3 is right; **v1 and v2 are 1.6–2.3 dB too loud**.
- Any stream on any voice with no filter routing: balanced (±0.1, v2 +0.65).
- v1 solo with fc held or resonance 0: still +1.6. The lever is reg 23 bit 2: silent voice 3 routed into the filter.

Steady probe (`proto95_pulse.rs`), voice 1 pulse direct, silent voices routed into the filter, vs nothing routed:

| routing | main | seed |
|---|---|---|
| v2 filtered | +1.50 | +1.47 |
| v3 filtered | +1.57 | +1.55 |
| v2+v3 filtered | +2.73 | +2.93 |
| v3 filtered, no mode | +1.30 | +1.34 |
| v3 filtered, HP | +1.07 | +1.08 |
| v3 filtered, fc 2047, r0 | +1.50 | +1.48 |

Cause: the fit ties all eight per-input-count mixer amps to one (`stage.rs` `die.mixer.value = [mixer; MIXER_INPUTS]`), fitted at the reference count 4 (all direct). Its open-loop gain is low (main 2.02, seed 1.41), so sidra's direct-path gain rises about 1.5 dB per input taken off the mixer, far more than the oracle's. No stimulus covers a direct voice while others are routed to the filter. On Wizball #7 main's filtered path, itself 1.5 dB too loud in steady state, cancelled the error; the seed corrects the filtered level and exposes it.

Separate, smaller: long releases (R=F) through waveform-0 stretches read about 4 dB quiet against the oracle with matching ENV3; not on Wizball #7's T2 path.

## Progress: the mixer-count slice (`feat/95-balance`)

Decided: fit a gain factor per mixer input count (relative to the reference count 4; centre, swing and tail shared) in dac_dc, from a new `Mixer` stimulus group (voice 1 sawtooth direct while 0–3 of voice 2, voice 3 and EXT IN are routed to the filter, under no mode, LP and LP+BP+HP: counts 1–7), scored by a dedicated level loss (each routing segment's dB error against the all-direct no-mode one). Distortion refits the shared amp and keeps the factors. Seams: `stimuli()`; the stage's recovery of synthetic per-count gains; an oracle-derived sidra-sid routing test.

- [x] `Mixer` stimulus group, at volume 8: at 15 the volume stage clips count 7's DC and hides its gain.
- [x] Per-count gain factors fitted in dac_dc by the level loss (synthetic recovery of counts 1–7 within 3 %); distortion keeps them. Superseded below.
- [x] sidra-sid routing test, red on the current parameters: voice 1's 166 Hz pulse direct, silent voices routed into the filter at FC 450, against reSIDfp's +0.26 dB (v2 LP), +0.77 dB (v2+v3 LP), +1.61 dB (v3, no mode), ±0.5 dB.
- [ ] Re-capture, refit, gates, `verify t2`, PR.

Falsified before the refit: dac_dc from the refit3 parameters on the real captures fits the factors 0.39, 0.57, 0.73, 1, 0.86, 0.88, 1.01 (counts 1–7), and Wizball's v2-LP step grows from +1.78 to +2.68 dB (oracle +0.26). The Mixer group's voice-1 level against the all-direct count 4 (oracle / refit3 / after the count fit):

| filt | vol 8, no mode | LP | LP+BP+HP |
|---|---|---|---|
| 00 | 0 / 0 / 0 | −1.36 / −1.21 / −2.25 | −3.38 / −3.17 / −3.10 |
| 02 | +0.06 / +1.79 / −0.26 | −1.11 / +0.51 / +0.50 | −2.85 / −1.94 / −2.88 |
| 06 | +0.51 / +3.97 / +0.37 | −0.44 / +2.30 / +0.09 | −2.51 / −0.60 / −1.72 |
| 0e | +0.96 / +6.80 / +1.10 | +0.28 / +4.52 / +0.78 | −2.61 / +0.89 / +0.89 |

Adding a mode matches the oracle (about −1.2 dB both); removing a direct input does not: the model rises 1.7–2.8 dB per silent voice routed away, the oracle 0.06–0.45. Filt 02 under LP is count 4, the anchor's own, and still 1.6 dB off: the count is the wrong variable. Voice 1's gain goes as g_direct / (g_feedback·(1+A) + Σg_inputs); with the mixer amp's low open-loop gain A the input conductances dominate.

Decided: fit the direct-input resistor (`resistors.direct`, fixed at 233.67 kΩ) in dac_dc against the Mixer group's level loss instead of per-count factors (rejected: raising the mixer amp's gain against the distortion shape; a direct × mode gain table; accepting Wizball #7 as known). The Mixer group, the level loss and the routing test stay.

- [x] dac_dc fits the direct resistor jointly with the levels (`ln` direct in the Nelder–Mead vector, cost mixer level − SNR); per-count factors removed. Synthetic routing test: every Mixer segment within 0.25 dB after the fit (red on the count fit).

Refit with the direct resistor alone fails the guard (high-resonance LP 2.60 against 1.496): across the chain's three dac_dc runs the direct resistor and mixer gain run away (588 → 1110 → 2454 kΩ, gain 6.9 → 9.8) while the mode resistor ships at its prefit 251.54 (distortion missed), and the filter stage refits the voice range to 21.9 under that, against dac_dc's 9.7 as shipped. Probe variants via `fit --score`: the filter stage's range passes the guard (1.38) but dac_dc drops to 28.1 dB.

Decided (B): fit the mode resistor with the direct one in dac_dc whenever Mixer routings are present (the Mixer group's LP and LP+BP+HP segments tie the filtered path's balance), and render `MODE_RESISTOR` from the voice levels' stage like `DIRECT_RESISTOR` (rejected: hold the direct resistor after the first dac_dc; a mixer loop gain separate from its clipping curve, kept as the fallback). Repeated dac_dc runs from refit3 then converge (direct 783, mode 233, gain 7.8).

- [x] Mode resistor in the joint levels fit; rendered from the levels stage (render test red, then green).
- [x] Refit: guard 1.153 (≤ 1.496); shipped filter 0.735 (refit3 0.759); dac_dc 41.59 met; seam-3 routing test green; `fit --score --check` passes. Direct 1750, mode 468, mixer gain 9.76.
- [x] `verify t2`: Wizball #7 passes; frees Cybernoid #2, Green_Beret #10, Hawkeye #7/#8/#9, Last_Ninja_2 #2, Platoon #2, Sanxion #2. New failure: Green_Beret #1 lsd 1.89 against 1.87.
- Regressed sidra-sid oracle tests: the fc 2047 BP peak sits at 20.0 kHz (reSIDfp 15.6, issue 101), the RES 15 rise from fc 1024 to 2047 is 0.9 dB (≥ 2, issue 102).

Cause candidate: the filter stage raised the voice range to 11.03 (refit3 3.71), zero 7.53, so a full-scale voice reaches about 14.4 V, above the 6581's 12 V VDD; the 6581's cutoff rises with signal level.

Decided: hold the fitted voice output within the supply (zero + range · (1 − zero level) ≤ VDD) in the stages that fit the range (rejected: stop the filter stage refitting the range, which reopens issue 92; re-plan the mixer model first).

- [ ] Voice output within VDD in the fit; refit; sidra-sid filter tests, guard, `verify t2` with no new failure; gates; PR.

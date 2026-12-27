# M5: Wizball T2 failures

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Eight Wizball subtunes (#1, #2, #4–#9) are `[[known]]` T2 failures, all judged against vsid. They are the cluster that issue 113 C set apart: a +2 to +5 dB lsd bias at all levels.

## Diagnosis (read-only)

- **Register use.** Every subtune routes all three voices through the filter at resonance 15 (`$D417` = `$F1`/`$F7`) and sweeps the cutoff (2 k–24 k cutoff writes per 60 s). #2 and #6 use LP (`$D418` = `$1F`); #4 uses LP+BP+HP (`$7F`). The voices play pulse waveforms.
- **The references agree.** Per-octave levels of reSID, vsid and reSIDfp agree within about 1 dB in shape, except vsid on #6. sidra tilts towards 100–800 Hz (about +2.5 dB on #2).
- **The spectral centroid is low.** On #2, sidra's spectral centroid follows the sweep, but sits at 0.89 of reSIDfp's and vsid's. The ratio is the same on each solo stem (0.892/0.893/0.892), so mixing between voices does not cause it. (Within one voice it is level-dependent; see Result 1.)
- **The error depends on the cutoff.** Binned by the FC11 in force (#2, v1 stem), the centroid ratio is 0.97 at FC 128–255, 0.85 at 512–767 and 0.90 at 1024–1279. The mixed-mode #4 is within 1 %.
- **Issue 108 already measured this gap.** Its noise probe put main's LP res 15 peak about 0.6 octave low at FC 640/768. Its tone probe put every build's LP res-15 resonance below the oracle's. No refit closed the gap; the `filter_high_res_max` guard (1.740) keeps it from getting worse. Wizball is the corpus case of that model gap.
- **A non-cause.** In #1 after 5.5 s, vsid is silent, reSIDfp has −89 dBFS and sidra has −105 dBFS of high-frequency floor. That is too quiet to drive the metrics.

Open question: is the gap a fit problem (parameters the filter stage cannot reach under its loss) or a model problem (the VCR or the resonance structure cannot place a res-15 LP peak where reSIDfp does at FC 512–768)?

## Result 1: fit or model probe

Prototype: branch `proto/114-lp-res15`. The probe is `xtask/tests/proto114.rs`; the sweeps, optimisers and logs are in `prototype/114-lp-res15/`. It runs a 110 Hz sawtooth through LP at resonance 0 and 15, FC 256–1280, against the fit-oracle (reSIDfp). Any 6581 filter parameter can be overridden from the environment.

**The reference's resonance moves with signal level, and sidra's barely does.** The table shows the LP res-15 peak at FC 384:

| sustain | reSIDfp | sidra |
| --- | --- | --- |
| 4 | 990 Hz | 1100 Hz |
| 8 | 1210 Hz | 1210 Hz |
| F | 2530 Hz | 1540 Hz |

- From sustain 4 to F, reSIDfp's peak rises 1.35 octaves at FC 384 and 0.16 octave at FC 640. sidra's rises 0.49 octave at FC 384 and falls slightly at FC 640.
- At low level the shapes agree (res-15 rms 2.7 dB). At full level reSIDfp has a broad +6–7 dB plateau to about 3.4 kHz, while sidra peaks narrower and lower, followed by a deep notch at about 1.6× the peak; reSIDfp's notch sits at about 2.5× the peak. The notches are nonlinear products: they move with level.
- That is Wizball's lower centroid. Its voices are loud pulses at resonance 15.

**No parameter set closes the gap.**

- One parameter at a time, ×0.5 and ×2: none of FC_VOLTS, VT, KP, N, THETA, AMP_GAIN, VOICE_R, BP_LEAK, LP_LEAK, RES_FB or RES_SCALE fixes the shape. The best, KP ×2, lowers rms from 4.90 to 3.93 dB but moves the peak further off. Neither `opamp_tau` (removed or doubled) nor `res_slope` (removed) causes the notch. AMP_GAIN ×10 sets Q, but the notch stays.
- A joint Nelder–Mead over 11 multipliers (filter-amp gain, VCR, cutoff, leaks, voice R, τ, slope), on res-15 rms + res-0 rms + 2·|oct| at sustain F: 4.90 → 4.06 dB. The noise filter loss rose from 0.993 to 1.516 and the high-resonance LP guard loss from 1.333 to 1.653.
- The VCR gate divider (`bp_gate`/`lp_gate`, a fixed die value the fit doesn't touch) is the only knob found that changes the level dependence. At input weight 0.50, sidra's FC 384 peak rises ×2.5 from sustain 4 to F, like reSIDfp's ×2.56, but the cutoff moves with it. A joint Nelder–Mead on the gate weight, FC_VOLTS, KP and VT, on sustain 4 and F together, settled at weight 0.525 (from about 0.53). The full-level FC 384 peak stayed 0.82 octave low, the noise loss rose to 1.569, and the guard loss rose to 2.498 (over 1.740).

**Verdict: a model problem, not a fit problem.** The die filter's VCR/integrator structure cannot reproduce how reSIDfp's resonance-15 LP peak rises and broadens with input level at FC 384–768, while it keeps its cutoffs and the noise loss. Any remedy changes the model's nonlinearity: how the signal enters the VCR's gate and source/drain terms, or the integrator op-amp's transfer. The clean-room rule (ADR 0001) applies: the target behaviour comes from oracle captures and `docs/` only.

## Decision: model prototype

- Q1 yes: prototype on `proto/114-lp-res15`, in order, stopping at the first that passes:
  - H1, a nonlinear leak: a triode NMOS with a fixed gate in place of the integrators' linear leak resistor;
  - H2, the integrators' own inverter transfer (gain and swing), apart from the HP summer's and resonance amp's;
  - H3, the VCR gate divider tied to the integrator's input node instead of its input voltage.
- Q2 yes: each hypothesis gets a small re-optimisation of FC_VOLTS, KP, VT and its own parameter on the tone probe at sustain 4, 8 and F. It passes only if all of these hold:
  - res-15 rms ≤ 3 dB at sustain F;
  - the FC 384 peak's rise from sustain 4 to F within 0.3 octave of reSIDfp's;
  - noise filter loss ≤ 0.993;
  - high-resonance LP guard loss ≤ 1.740.
- Q3 yes: on a pass, a full `cargo xtask fit` and `verify t2` on the prototype branch come before any production design.

## Result 2: structural hypotheses H1–H3 (all fail)

The prototype is on `proto/114-lp-res15`: env switches in `sidra_sid::proto`, the probe `xtask/tests/proto114.rs`, and the optimisers and logs `prototype/114-lp-res15/opt114{c,d,e}.*`.

Each hypothesis was jointly re-optimised with FC_VOLTS, KP and VT, minimising res-15 rms plus res-0 rms at sustain 4 and F, plus the level-rise error. Results at the best point:

| | rms res15 at F | FC 384 rise (4→F, oct) | filter loss | high-res guard |
|---|---|---|---|---|
| target | ≤ 3 | 1.35 ± 0.3 | ≤ 0.993 | ≤ 1.740 |
| shipped | 4.90 | 0.49 | 0.993 | 1.333 |
| H1 triode leak (gate 11.7 V, kp 8.9e-7) | 4.35 | 0.39 | 4.294 | 7.038 |
| H2 integrator amp (centre ×1.012, gain ×1.018, swing ×0.953) | 4.46 | 0.64 | 1.143 | 1.525 |
| H3 gate tap on vx | 3.37 | −0.11 | 3.911 | 5.852 |

- H2 is the only one that keeps the guard. None reproduces the oracle's level-dependent resonance at low FC.
- H3 removes level coupling, as expected, so the coupling through vin is needed but is not enough.
- Verdict: the missing level dependence lies outside the integrators' leak, amp transfer and gate tap.

## Result 3: level map

Method: the probe test `proto114_level_map` on `proto/114-lp-res15` (log `prototype/114-lp-res15/levelmap.log`). It plays a 110 Hz saw at sustain 4, 8 and F, in LP, BP and HP at RES 0 and 15, with FC 256, 384, 640 and 1024. The transfer is the filtered output over the unfiltered output, per harmonic.

Peak frequency in Hz, sustain 4 → 8 → F:

| setting | reSIDfp | sidra |
|---|---|---|
| BP res 0, FC 256 | 330 → 550 → 770 | 550 → 550 → 550 |
| BP res 0, FC 384 | 1210 → 1430 → 1650 | 1100 → 1320 → 1320 |
| BP res 15, FC 256 | 550 → 770 → 1870 | 550 → 660 → 1210 |
| BP res 15, FC 384 | 1210 → 1430 → 2970 | 1210 → 1430 → 1650 |
| HP res 15, FC 384 | 1210 → 2310 → 3410 | 1430 → 1650 → 2310 |
| LP res 15, FC 384 | 990 → 1210 → 2530 | 1100 → 1210 → 1540 |
| any mode, FC 640 and 1024 | within about ±0.2 oct | within about ±0.2 oct |

Findings:
- The oracle's level dependence lives in the integrator loop that all modes share. It is present at RES 0 too (BP at FC 256 rises 1.2 octaves), so it is not the resonance path.
- It is confined to low FC (≤ 384), where the VCR sits near threshold. sidra's integrator conductance there is much less sensitive to signal swing. This fits H1–H3 failing (Result 2).
- Fit coverage gap: the fit's filter stimulus (`stimuli.rs` `filter`) is full-scale noise only, at sustain F. The distortion group's saws reach only LP at FC 1024. So `xtask fit` never sees the low-FC level dependence and cannot constrain it.
- Also seen: sidra's res-15 peak gain is 2–5 dB above the oracle's at FC 256 and 384, and its BP and HP passband is about 3 dB higher.

## Result 4: a level-aware parameter fit (fails)

- Method: `prototype/114-lp-res15/opt114f.py` and its log, on the proto branch.
- Parameters freed: GATE_W (both gates), VT, N, KP, THETA, FC_VOLTS and FC_2R, under Nelder–Mead with 300 evaluations.
- Objective: the quick level map's mean |peak octave error| plus 0.05 × the mean |gain error in dB|.

| | quick map oct / dB | rms res15 at F | FC 384 rise (oct) | filter loss | high-res guard |
|---|---|---|---|---|---|
| shipped | 0.341 / 2.00 | 4.90 | 0.49 | 0.993 | 1.333 |
| best | 0.318 / 2.07 | 4.49 | 0.32 | 1.230 | 1.745 (fails 1.740) |

- The fit barely moves: GATE_W goes from 0.53 to 0.532, and VT, N, KP and θ change by under 7 %.
- The BP res-0 FC 256 peak rises 330 → 440 → 550 Hz, against reSIDfp's 330 → 550 → 770.
- Verdict: no parameter set of the current model gives reSIDfp's low-FC level sensitivity. The structural candidates H1–H3 do not give it either (Result 2).

## Result 5: swing analysis

Sources on the proto branch:
- the probe tests `proto114_swing` and `proto114_dc_shift`;
- `prototype/114-lp-res15/convexity.py`;
- the logs `swing.log` and `dcshift.log`.

BP integrator at BP RES 0, by FC and sustain (sidra, shipped parameters):

| FC | sustain | mean ∂I/∂vin (µS) | vin range (V) | vp−vx range (V) | mean vp−vx (V) |
|---|---|---|---|---|---|
| 256 | 0 | 3.17 | 6.571..6.584 | 0.059..0.070 | 0.061 |
| 256 | 4 | 3.15 | 6.523..6.991 | −0.019..0.402 | 0.058 |
| 256 | F | 3.35 | 6.189..8.038 | −0.408..1.243 | 0.034 |
| 384 | 4 | 11.04 | 6.552..6.985 | 0.155..0.536 | 0.204 |
| 384 | F | 11.03 | 6.342..8.027 | −0.147..1.364 | 0.200 |

- **sidra's in-loop conductance is flat with level:** +6 % at FC 256 and 0 % at FC 384 from sustain 4 to F. reSIDfp's peak shift implies about ×2.3 and ×1.36.
- **The EKV curve itself is not the problem.** Computed open-loop (sine swing at the measured amplitudes, gate weight 0.53), it rises ×2.56 at FC 256 and about ×1.5 at FC 384 at sidra's own operating point. That is close to the oracle, and holds for any n from 0.7 to 1.6.
- **The integrator's DC self-bias is small.** The mean overdrive falls only from 0.061 to 0.034 V, and vx moves with vin, which shrinks the drive.
- **The loss happens in the loop.** It comes from the waveform the loop presents (the HP output is spiky, near rest most of the time) and from vx moving with vin. Mean ∂I/∂vin is only a proxy; the describing-function conductance would be the right measure.
- **Output DC is not observable:** both the captures and sidra's output are high-passed, so `proto114_dc_shift` reads 0 everywhere.
- **Status:** the root cause is not yet identified. The next diagnostic would be an open-loop integrator testbench measuring the fundamental-frequency conductance against amplitude, compared with a phenomenological g(level) inferred from the oracle's level map.

## Parked

Parked on the user's decision; it goes back to `open`. The 8 Wizball known entries stay tied to this ticket. For a fresh attempt, start at the Result 5 "Status" bullet (the open-loop integrator testbench). Everything is on `proto/114-lp-res15`.

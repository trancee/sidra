# Close the 6581 distortion fit gap: direct voice increments

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: [90-m5-fit-distortion-structure.md](90-m5-fit-distortion-structure.md)

## What

Issue 90 gave the die filter a separate volume amp and a biased EXT IN, so sidra now reproduces the oracle's voice-independent mixer and volume DC offsets (including the −23 k volume step of an empty mixer). The distortion stage still misses its 40 dB target.

The remaining mismatch: a full voice routed direct raises the output by about half the oracle's increment, measured against those DC offsets. Fitting the probe and the distortion stimuli together trades one against the other, and freeing the mixer and volume feedback-resistor scales did not close the gap. This structure cannot reach 40 dB.

Candidates to investigate, each justified from the die or the schematic:

- The voice's contribution to the mixer: its input resistor and the voice DAC's output swing.
- Whether direct voices pass through a path that the DC offsets do not see.

Tools: branch `proto/90-dc-structure` (`probe90.rs` for the static probes, `fitdc90.rs` with the NM drivers for per-group SNR).

Also: the dac_dc stage's alternation of the levels (now 9-D) and the voice DC code stalls short of the truth. In `dac_dc_recovers_the_voice_dc_…` it converges 0x317 → 0x30E → 0x30C → 0x30B and holds at 65.5 dB, while the truth (0x300) holds at 103 dB. Neither more Nelder–Mead iterations nor more rounds move it, so the test's tolerance is ±0x10. A joint search (refitting the levels per code, or folding the code into the levels' search) would close it. Split to [103](103-m5-dac-dc-voice-dc-stall.md).

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `distortion` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [ ] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

## Prototype (branch `proto/93-voice-increment`, `prototype/93-voice-increment/README.md`)
- A distortion-only refit from `fitted.rs` reaches 19.8 dB: the chained fit is in a local minimum.
- A linear amp tail is not enough on its own (19.3 dB); Nelder–Mead collapses the mixer to near-linear.
- About 55 % of the residual is in empty-mixer segments: the oracle drops ~23k, the sim stays at the amp centre.
- Static levels fit a saturating mixer with a tail (0.25k rms), but only with ρ ≈ 0.13, not the die's 1.41.
- Corrected: the prototype first ran the pre-fit filter; with the fit chain's filter, a plain refit gains nothing (16.5 dB).
- The voice resistor can't carry the level: the filter stage pins it (log-PSD 0.92 → 2.7 dB at 755 kΩ).

## Resolution (partial): amp tails + mode resistor in the distortion stage
- `Amp` gains a `tail` (the NMOS inverter driver's triode slope past the knee).
- The distortion stage also fits both amps' tails and the mode resistor. Its log-PSD loss removes a common level, so the filter stage leaves the filtered path's level into the mixer unfitted.
- Full fit: distortion 16.82 → **21.27 dB**, still missed (target 40). Mode resistor 755 kΩ vs die 251.5 kΩ (Placeholder, since distortion missed). The amps ship from dac_dc (met), so their tails are 0 in `fitted.rs`.
- Other stages unchanged (dac_dc 40.866 met, combined 16.168, filter 0.923).
- Remaining gap: no single structural cause found. Next suspects:
  - the placeholder filter's absolute level and shape (issue 92);
  - the dac_dc voice_dc stall (0x30B vs 0x300; not addressed here).

## Progress note — EXT tie probe (parked)

Prototype `proto/93-residual` (README, `lm93`/`mix93r`/`seg93r` probes):
- Shipped values score 4.97 dB on the distortion stimuli; 19.6 dB is only the distortion stage's own end point. dac_dc and distortion optima exclude each other under the tanh amp (joint fit confirms).
- Measured 49-knot amp (LM): Dac 33.35 / Dc 40.08 / Distortion 26.12; the mixer curve comes out nearly flat (implausible for a passive network).
- Oracle invariant: with silent voices and modes off, a silent voice and EXT IN are interchangeable mixer inputs. Tying EXT IN = voice zero (knots): 35.34 / 40.06 / 26.92.

Shipping the tie with the tanh model (branch `feat/93-ext-tie`, not merged): full fit dac_dc 39.63 (missed; main 41.19), filter 0.740 (main 0.704), distortion 20.46 (main 19.61); the shipped amps fall to the distortion basin's flat mixer and the mute tests fail.

Verdict: parked. The tie is physically supported, but the 40 dB distortion target needs a better amp/mixer structure before it can pay off.

## Decision (round 1, after the EXT tie was parked)

- On a throwaway branch, prototype a die-structured mixer and volume stage. Each is an NMOS inverter op-amp with real input and feedback resistors, solved through the same op-amp transfer tables as the filter integrators, replacing the fitted tanh curves. The mixer's gain then follows the number and resistance of its connected inputs.
- Adopt the EXT IN = silent-voice tie as part of that structure.
- The voice DC code stall is split to issue 103.
- Stop rule: if the prototype stays below 30 dB on distortion with dac_dc ≥ 40 dB, stop and ask whether to revise the 40 dB distortion target.
- Test seams are agreed after the prototype.

## Decision (round 2)

The mixer and volume stages are already inverter op-amps with the die's resistors, solved by KCL. What limits the fit is each amp's fitted tanh-plus-tail curve. Refined prototype:

- Derive the amp transfer from transistors: an NMOS inverter with an enhancement driver and a depletion load on the 12 V VDD, from textbook square-law and triode equations, cascaded in stages.
- One design is shared by the mixer, volume and filter amps. Each amp differs only by its fitted bias.

## Prototype result (NMOS amp; branch `proto/93-nmos-amp`, `prototype/93-nmos-amp/README.md`)

Joint Levenberg–Marquardt fit over the Dac, Dc and Distortion references (per-group mean SNR, dB):

| model | dac | dc | distortion |
|---|---|---|---|
| shipped tanh | 36.82 | 45.75 | 7.10 |
| NMOS 1 stage, mixer+volume | 27.95 | 29.02 | 13.42 |
| NMOS 1 stage, +filter amp | 29.93 | 26.80 | 14.49 |
| NMOS 3 stages | 6.72 | 4.20 | 6.21 |
| NMOS 1 stage, own design per amp (upper bound) | 32.55 | 32.18 | 18.56 |

The recorded distortion loss (20.9) is a distortion-only optimum: that stage refits the amps, and the shipped amps come from dac_dc. Jointly, the shipped set scores 7.1 dB on distortion.

Verdict: stop rule hit. The shared NMOS curve trades about 12 dB of DAC/DC for about 7 dB of distortion. Even with its own design per amp (the upper bound), it stays below the tanh model on DAC/DC and below 20 dB on distortion, so the amp curve's shape is not the limit.

## Error breakdown (round 3 input)

The user kept the 40 dB target (no revision). Per-segment error shares with the shipped tanh set (`nmos93 seg`) show that the distortion loss is dominated by EXT IN routed into the filter, not by the saw distortion:

- saw part: 19.6 dB
- DC structure before EXT is filtered: 15.6 dB
- EXT-filtered tail (FILT bit 3, silent voices): 0.76 dB, about 90% of the error energy

Direct EXT segments match. The oracle's level swings by thousands of sample units when EXT enters the filter; the model's barely moves.

## Oracle step probe (branch `proto/93-nmos-amp`, `ext93`)

Jumps 1 ms after removing inputs from the mixer (vol F, mode 0F), oracle vs model: EXT only −2007 vs +3464; one silent voice −1967 vs −2526; three voices −7215 vs −12731; all four (empty mixer) −32626 vs −9631. (The volume 0→F step is 14029 in both.)

- EXT IN behaves exactly like a silent voice in the oracle, which confirms the tie.
- The model's fitted EXT bias sits on the wrong side of the mixer centre.
- The oracle's mixer is strongly nonlinear in its connected-input count: removing the last input moves it about 13× as far as removing any other.
- FC and RES do not affect these steps.

## Decision (round 3) and per-n prototype result

- Adopt the EXT tie: EXT IN equals the voices' zero level.
- Prototype a mixer amp curve per connected-input count n.

Result (`mix93`, branch `proto/93-nmos-amp`): joint LM, converged in 18 iterations, dac 36.92, dc 41.23, distortion 35.96 (shipped: 36.82 / 45.75 / 7.10).

Fitted values:

- empty mixer centre 8.57 V
- n 1–5: centres about 7.0 V, gains 0.62–0.96 rising with n
- zero 8.06 V
- mode resistor 188 kΩ

The input count, not the amp curve shape, carried the distortion gap. Not yet checked: the filter stage loss and T2.

## Decision (rounds 4–5): implementation

- Registry: `DieFilter.amp` becomes `mixer: Param<[Amp; 8]>`, the mixer amp's curve by connected-input count (direct voices and EXT, plus selected modes). `ext_in` is removed: EXT IN sits at the voices' zero level (`voice_volts.zero`).
- The filter amp's centre stays tied to the mixer, now to the n = 4 curve (everything direct, the state dac_dc measures).
- The fit's levels sub-stage uses a deterministic Levenberg–Marquardt with a finite-difference Jacobian, replacing Nelder–Mead.
- The distortion stimulus is extended to reach n = 6 and 7 (two and three modes), so every count is fitted; this needs an oracle recapture.
- dac_dc fits only the n = 4 curve (the only count its references reach); distortion fits every count.
- Test seams:
  - (a) at `Sid` output, an empty mixer settles at a different DC than one carrying a silent voice;
  - (b) a filtered EXT IN equals a filtered silent voice;
  - (c) the existing `fit --check` and T2 gates.

## Progress (branch `feat/93-mixer-per-count`)

- Done:
  - EXT IN is tied to the voice zero (seam b).
  - The mixer has a curve per input count (seam a); until the regenerated `fitted.rs` lands, the registry bridges it to the single fitted amp.
  - LM levels with log-space gain, swing and mode, a central-difference Jacobian, tolerance 1e-6 and 16 rounds.
  - The renderer writes `MIXER: Param<[Amp; 8]>`.
  - The distortion stimulus reaches n = 6 and 7.
- Running: the full `cargo xtask fit`, then the registry switches to `fitted::MIXER`, followed by the gates, `fit --check` and T2.

## Full-fit result (round 6 input)

- LM in dac_dc reached 39.15 in a basin the filter cannot fit from: zero 10.7 V, volume amp centre 1.6 V at its rail. The filter then reached only 12.0 log_psd_db. Fix: dac_dc keeps Nelder–Mead; LM fits only the distortion curves.
- Then the fit reached:
  - dac_dc 39.45 (missed; 41.28 shipped, the EXT tie removes `ext_in`'s freedom);
  - filter 0.98 (0.90 shipped);
  - distortion 26.32 (20.91 shipped).
- The distortion LM lands degenerate: the gains of counts 1 and 4 fall to ~0 (1e-18, 3e-81) and the volume amp's to 0. Those amps become straight lines through their tails (0.50, 5.7); the zero sits at 3.4 V.
- T2 median snr / lsd: main 13.07 / 2.82; strict registry (missed stages fall back to pre-fit) 10.11 / 4.83; adopting the missed values 8.49 / 3.24. Both are worse than main.
- The prototype (36 dB) differed: it fitted jointly over the Dac, Dc and Distortion references, had no tails, and started from the shipped fit.

## Round 6 result (joint fit, no tails)

- Decision: the distortion LM fits over the Dac, Dc and Distortion references jointly with tails fixed at 0; loss is reported on the Distortion references only.
- Full fit (release, 2 h 23 min):
  - dac_dc 37.35, then 39.45 (missed the 40 target);
  - filter 0.98;
  - distortion 25.06 (missed; 20.91 shipped).
- Fitted values: mixer gains 2.51, 2.45, 0.40, 1.00, 1.00, 1.30, 1.40, 1.35. Centres for 1–7 inputs sit near 3.6–4.3 V with the swing at the lower rail. Volume amp: centre 4.31, gain 6.22. Zero 3.67 V; mode resistor 237 kΩ.
- T2 adopting these values: median snr 10.74, lsd 3.14 (known failure 87-90). Better than run 2, but still worse than main (13.07 / 2.82).

## Round 7 result (third start from the shipped fit)

- Decision: the distortion stage adds a third start from a frozen copy of the values shipped before this issue: mixer and volume amps, the voices' zero level and the mode resistor. They are held as constants in xtask, so `--check` stays reproducible.
- Full fit (2 h 54 min): dac_dc 37.35, then 39.45; filter 0.98; distortion 25.06. `fitted.rs` is byte-identical to round 6: the shipped start loses on the joint SNR, so the same rail-bound solution wins.

## Decision (round 8): park the per-count fit

- The fit's references and T2 disagree. Every per-count fit that raises the distortion snr_db lowers T2 below main, and the EXT tie alone costs dac_dc its target (39.45 vs 40). `fitted.rs` must stay the fit's own output (E6), so the tie cannot ship with main's values.
- Shipped from this issue: the registry shape (`DieFilter.mixer: Param<[Amp; 8]>`, a curve per connected-input count) and the renderer writing `MIXER`. Every count carries the one curve that dac_dc and distortion fit, so the output and the fit match main. EXT IN stays a free, fitted bias.
- Parked, kept on branch `proto/93-mixer-per-count` (primary source): the EXT tie, the per-count Levenberg–Marquardt fit (joint, tail-free, with the frozen shipped start), the six- and seven-input stimuli, and the `probe93` example. Follow-up: [104-m5-mixer-per-count-fit.md](104-m5-mixer-per-count-fit.md).

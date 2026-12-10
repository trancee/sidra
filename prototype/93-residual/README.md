# PROTOTYPE: issue 93, the 6581 distortion gap after PRs #57–#60 (throwaway)

Question: where does the distortion stage's 19.6 dB fall short of 40 dB, now that the filter owns the voice range and the combined stage is exact?

## Probes (`xtask/examples/`)
- `seg93r.rs`: scores the shipped `Params::of` and the chain's `fitted.rs` values, reruns the distortion stage from the chain values, and prints the per-segment residual at its end point.
- `eval93r.rs`: scores the end point on the Dac and Dc groups, and scans the mode resistor.
- `joint93r.rs`: one levels fit over Dac + Dc + Distortion together, started from each basin.

## Findings
1. **The shipped 6581 scores 4.97 dB on the distortion stimuli**; the chain values with the `dac_dc` amps score 5.07 dB. The 19.6 dB in `fitted.rs` belongs to the distortion stage's own end point. Its amps are discarded because `dac_dc` (met) owns them.
2. A distortion refit from the chain values reaches 20.75 dB (1331 s). The mixer amp ends nearly linear (gain 0.018, centre 2.84 V); `dac_dc` has gain 4.68, centre 5.34 V.
3. The two optima exclude each other:

| Values | Dac | Dc | Distortion |
|---|---|---|---|
| Chain (`dac_dc`) | 36.7 | 45.7 | 5.1 |
| Distortion end point | 16.2 | 39.5 | 20.7 |

4. The mode resistor is sharply pinned at the end point: 150 / 275 / 400 / 550 kΩ give 15.9 / **20.75** / 18.1 / 15.0 dB. 275 kΩ is close to the die's 251.5, so the earlier 2× direct/filtered error is gone in this basin.
5. The residual at the end point is spread out:
   - static DC errors of 1–2.5 k with mixed signs across routings;
   - the direct saw's AC at about 0.6× the oracle's, and the LP-filtered saw's at about 1.5×.
6. **A joint levels fit over Dac + Dc + Distortion** (`joint93r.rs`; the mean of the per-reference SNRs) stays in whichever basin it starts in, and neither serves all three:

| Start | Joint | Dac | Dc | Distortion |
|---|---|---|---|---|
| Chain basin | 29.46 | 37.16 | 45.86 | 5.35 |
| Distortion basin | 29.67 | 36.41 | 38.56 | 14.03 |

In the distortion basin the mixer stays near linear (gain 0.0185, centre 2.85 V) and the mode resistor moves to 298 kΩ.

## Verdict
No parameter set of the current amp model (tanh plus linear tail) fits the DAC/DC and distortion stimuli together. The conflict is the shape of the amp's transfer curve, not the mode resistor. As in issue 94, a compact parametric shape looks like the limit.

## Option A: measured amp transfers (`lm93.rs`, `registry::Amp::knots`)
- The prototype `Amp.knots` holds the output at inputs 0, 0.25, …, 12 V (49 knots), linear between them; it replaces the tanh when set (`filter/tables.rs`).
- `lm93.rs`: Levenberg–Marquardt over both amps' knots (monotone-projected), EXT IN, the zero level and the mode resistor (101 parameters), jointly over Dac + Dc + Distortion. Residuals are level-matched, decimated ×51 and normalised per reference; one iteration takes about 45 s on 14 cores.
- With 17 knots (0.75 V spacing) the grid is too coarse: the volume amp falls 5.3 → 0 V within one knot.

| Start | Dac | Dc | Distortion |
|---|---|---|---|
| Distortion basin, 49 knots | **33.35** | **40.08** | **26.12** |
| Chain basin, 49 knots | 30.60 | 38.57 | 7.21 |
| (tanh, distortion only) | 16.19 | 39.46 | 20.75 |
| (tanh, joint) | 36.41 | 38.56 | 14.03 |

- LM stalls after 5 iterations: λ climbs with no further decrease.
- The mixer's measured curve is nearly flat: it falls from 3.02 V to 2.26 V across the full 0–12 V input, a slope of about −0.016. That is a passive network, not a high-gain inverter, so it is **not physically plausible**. The volume amp is a steep inverter: it falls 5.3 → 0 V between inputs 2 and 3.5 V.
- Residual at 26 dB (`lm93 endpoint 0 /tmp/lm93_x_end.txt`):
  - about 22 % is in segments 29 and 38: a silent voice 1 routed into the filter (FILT 01), no filter output selected (mode 0F). There the oracle's mean is +1.3 k above the simulation's and its AC is about 1.4× the simulation's;
  - the direct saw's AC is still about 0.8× the oracle's.

## Option B — static routing structure

- Oracle invariant: with silent voices and mode outputs off, a silent voice and EXT IN are interchangeable mixer inputs (removing either gives the same level). Direct-input staircase volF−vol0: 4→14.2k, 3→12.3k, 2→9.9k, 1→6.9k, 0→−23.1k (compressive).
- sidra uses the same direct resistor for EXT and voices, so the symmetry requires EXT bias == silent-voice (zero) level. The untied LM end point broke it (ext 7.64 vs zero 6.90; one-direct case 0.7k vs oracle 6.9k).
- **Tied fit** (`TIE=1 lm93 endpoint 40`, seeded from the 26 dB end point, x in `lm93_x_tie.txt`): **Dac 35.34 / Dc 40.06 / Distortion 26.92** (untied 33.35 / 40.08 / 26.12), one parameter fewer. ext = zero = 7.194 V, mode 241.5 kΩ (die 251.5).
- Mixer knot curve is still nearly flat (3.02 → 2.26 V over 0–12 V, mid slope −0.047). Volume curve collapses to 0 above ~4 V. Distortion still well short of 40 dB.
- Verdict: EXT tied to zero is structural and should be adopted; the passive-looking mixer remains unexplained.

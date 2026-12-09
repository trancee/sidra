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

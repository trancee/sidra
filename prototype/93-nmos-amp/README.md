# PROTOTYPE (issue 93, throwaway): transistor-level NMOS op-amp

Question: does one shared square-law NMOS inverter design (enhancement driver, depletion load,
12 V VDD), with the amps differing only by bias, fit Dac, Dc and Distortion jointly where the
tanh+tail curve cannot?

Run: `ON=3 STAGES=1 cargo run --release -p xtask --example nmos93 -- fit 40` (`base` with
`RAW=1` prints the shipped tanh baseline). Hook: `sidra_sid::filter::tables::proto`.

Joint per-group mean SNR (dB), the fit's harness (comparison high-pass, `centred`):

| model | dac | dc | distortion |
|---|---|---|---|
| shipped tanh (dac_dc fit) | 36.82 | 45.75 | 7.10 |
| NMOS 1 stage, mixer+volume | 27.95 | 29.02 | 13.42 |
| NMOS 1 stage, +filter amp | 29.93 | 26.80 | 14.49 |
| NMOS 3 stages, mixer+volume | 6.72 | 4.20 | 6.21 |
| NMOS 1 stage, own design per amp (`PER=1 ON=7`) | 32.55 | 32.18 | 18.56 |

The recorded distortion loss 20.9 is a distortion-only optimum: that stage refits the amps and
the shipped amps come from dac_dc.

Verdict: stop rule hit (distortion < 30 with dac_dc < 40). A shared NMOS curve trades about 12 dB
of DAC/DC for about 7 dB of distortion; it doesn't close the gap.

Upper bound (own driver/load/λ per amp, converged): still below tanh on DAC/DC and below 20 dB on
distortion. The amp curve's shape is not what limits the joint fit.

## Where the distortion loss comes from (`RAW=1 ON=0 nmos93 seg`, shipped tanh)

The saw part scores 19.6 dB, the DC structure before EXT is filtered 15.6 dB, and the tail
that routes EXT IN into the filter (FILT bit 3, silent voices, segments 73–84) only 0.76 dB.
That tail holds about 90% of the error energy. Direct EXT segments (FILT 00) match. The oracle's
level swings by thousands of units when EXT enters the filter; the model's barely moves.

## EXT and input-count steps (`nmos93`'s sibling `ext93`, log `ext-steps.log`)

Jumps 1 ms after removing inputs from the mixer (vol F, mode 0F, FC 1024), oracle vs model,
in oracle units (volume 0→F step 14029 both):

| filt 00→ | removed | oracle | model |
|---|---|---|---|
| 08 | EXT | −2007 | +3464 |
| 01 | voice 1 | −1967 | −2526 |
| 07 | 3 voices | −7215 | −12731 |
| 0F | all 4 (empty mixer) | −32626 | −9631 |

EXT is a silent voice in the oracle (tie confirmed); the model's EXT bias has the wrong side of
the mixer centre. The oracle's mixer is strongly nonlinear in its input count: removing the last
input moves it about 13× as far as removing any other. FC and RES don't change these steps.

## Per-input-count mixer curve + EXT tie (`mix93 fit 40`, log `mix93.log`)

A tanh mixer curve per connected-input count n (counts 0–5 occur in the references), EXT IN tied
to the voices' zero level, the volume amp, the zero level and the mode resistor; joint LM,
converged in 18 iterations:

| model | dac | dc | distortion |
|---|---|---|---|
| shipped tanh | 36.82 | 45.75 | 7.10 |
| per-n mixer + tie | 36.92 | 41.23 | 35.96 |

Fitted: empty mixer (n 0) centre 8.57 V; n 1–5 centres 6.98–7.05 V, gains 0.68, 0.62, 0.69,
0.83, 0.96; zero 8.06 V; mode resistor 188 kΩ. The input count, not the amp curve shape, carried
the distortion gap. Unchecked: the filter stage loss and T2.

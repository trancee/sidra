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

The recorded distortion loss 20.9 is a distortion-only optimum: that stage refits the amps and
the shipped amps come from dac_dc.

Verdict: stop rule hit (distortion < 30 with dac_dc < 40). A shared NMOS curve trades about 12 dB
of DAC/DC for about 7 dB of distortion; it doesn't close the gap.

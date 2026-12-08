# PROTOTYPE (issue 92, throwaway): why the 6581 filter loss went 0.702 → 0.923

Question: what made the filter stage regress after issue 90, and can it be recovered?

Probes: `xtask/examples/probe92.rs` (filter log-PSD under level variants, `REFIT=1` refits the
filter stage), `xtask/examples/probe92dac.rs` (dac_dc SNR, `REFIT=1` refits dac_dc;
`PIN_RANGE=<v>` pins the voice range via a hack in `stage.rs` levels()). Raw outputs: `*.txt`.

| Variant | filter fixed | filter refit | dac_dc fixed | dac_dc refit |
|---|---|---|---|---|
| current (range 1.18) | 0.923 | — | 40.866 | 41.499 (range 1.12) |
| old amps | 0.907 | — | — | — |
| old voice volts (range 2.10) | 1.566 | 0.717 | 27.963 | 40.838 (range pinned 2.10) |
| old amps + volts | 1.535 | 0.695 | 32.103 | — |

Also: scaling voice deviation by k and mixer-amp gain by 1/k is *not* invariant (closed-loop
amp): k 1.4 → 27.98, k 1.78 → 22.11 at fixed values.

## Verdict

- The regression is the voice range: issue 90's dac_dc refit chose 1.18 (from 2.10). The filter
  fitted under 1.18 can only reach 0.923; under 2.10 it reaches ~0.70. The free voice resistor
  does not compensate.
- dac_dc barely identifies the range: pinned at 2.10 it refits to 40.84 (target 40), free 41.50.
  It is a near-ridge there; the filter stage is what pins it.
- Even at range 2.10 the filter misses 0.6 (~0.70), so the stopband floor / RES 14–15 items of
  the issue remain.

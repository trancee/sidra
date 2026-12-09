# Close the 6581 filter fit's FC- and mode-structured residual

Type: slice
Status: open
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

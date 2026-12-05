# Close the 6581 filter fit gap

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

The filter stage reaches 3.04 dB log-PSD against the 0.6 target, with VCR vt 0.134, kp 2.43e-5 and n 1.04. Fitting the VCR alone can't match the cutoff curve. Check the FC DAC mapping, the resonance switches (the RES polarity question in the registry) and the integrator topology against the `filter` captures.

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `filter` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [ ] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

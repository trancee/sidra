# Close the 6581 distortion fit gap

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

The distortion stage reaches 8.8 dB SNR against the 40 dB target, and drove the voice zero level to −6.8 V and the op-amp gain to 1.75. Both are unphysical, so the stage is compensating for errors upstream. Revisit it after issues 87 and 89, then add physical bounds if it still drifts.

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `distortion` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [ ] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

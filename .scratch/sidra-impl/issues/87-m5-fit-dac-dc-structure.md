# Close the 6581 dac_dc fit gap

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

The first real fit (issue 46) reached 14.3 dB SNR against the 40 dB target, and drove `voice_dc` to 0xFFF, the edge of its range. With the comparison high-pass fitted (1.206 Hz), the `dc` group peaks at ~24 dB, while the `dac` group stays near 1–2 dB. In the saw-ramp segment (ctrl 0x21), reSIDfp rises positive and decays while sidra goes negative. Find the structural difference before refitting. Candidates: the waveform DAC's sign or non-linearity, step sizes across volume, or the voice DC path.

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `dac_dc` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [ ] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

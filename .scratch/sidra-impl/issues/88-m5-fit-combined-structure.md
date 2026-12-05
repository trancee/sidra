# Close the 6581 combined-waveform fit gap

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

The exact threshold sweep from issue 46 reaches 15.3 dB raw SNR on OSC3 against the 40 dB target. pulse+saw and pulse+saw+tri already match bit-exactly, but saw+tri (0x31) and pulse+tri (0x51) leave ~3–4 % of samples wrong, mostly in single low bits. The neighbour pull-down family can't express what reSIDfp produces. Extend the model, for example with asymmetric or longer-range neighbour weights. This also covers the deferred `SID/wb_testsuite`, `noisewriteback` and `wf12nsr` rows in `verify t1`.

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `combined` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [ ] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

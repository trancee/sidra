# Close the 6581 combined-waveform fit gap

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

The exact threshold sweep from issue 46 reaches 15.3 dB raw SNR on OSC3 against the 40 dB target. pulse+saw and pulse+saw+tri already match bit-exactly, but saw+tri (0x31) and pulse+tri (0x51) leave ~3–4 % of samples wrong, mostly in single low bits. The neighbour pull-down family can't express what reSIDfp produces. Extend the model, for example with asymmetric or longer-range neighbour weights. This also covers the deferred `SID/wb_testsuite`, `noisewriteback` and `wf12nsr` rows in `verify t1`.

## Acceptance criteria

- [x] `cargo xtask fit` meets the `combined` target per combination, so the registry picks up its fitted values (`Param::fitted_or`) for saw+tri, pulse+saw and pulse+saw+tri. pulse+tri (15.96 dB) stays a placeholder and moves to [94](94-m5-fit-pulse-tri-structure.md); the pooled stage reads 16.17 dB (was 15.26).
- [x] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

## Findings

Prototype: branch `proto/88-combined` (`prototype/88-combined/`, `xtask/examples/probe88.rs`).

- The oracle's OSC3 is a deterministic function of the 12-bit AND for every combination.
- saw+tri is exact with an asymmetric pull-down (`Pulldown { above: Reach, below: Reach, threshold }`); the symmetric model leaves 2 533 wrong samples.
- pulse+saw and pulse+saw+tri are the plain AND (threshold 0).
- pulse+tri is LP-separable per bit, but compact families plateau at 14.8–22.5 dB; see issue 94.
- The sweep weights each bit error by its squared significance, and provenance is now decided per combination (`Fitted.combined_snr`).
- `verify t1` rows (`wb_testsuite`, `noisewriteback`, `wf12nsr`, `env_test`) are unchanged from main: they involve noise combinations or the envelope rather than the pull-down; the 8580 rows are deferred to M7.

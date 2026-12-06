# Close the 6581 filter fit's last gap: stopband floor and high resonance

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [89-m5-fit-filter-structure.md](89-m5-fit-filter-structure.md)

## What

After issue 89 the filter stage reaches 0.702 log_psd_db against the 0.6 target. The loss splits into per-segment level errors (~0.5 dB rms) and spectral shape (~0.57). The largest contributions:

- **Low-pass stopband at low FC.** At FC 0–256 the oracle's LP output flattens about 72 dB below its passband above ~13 kHz, 3–5 dB above sidra's. It is ~50× the int16 quantization floor, so it is signal: a leak or feedthrough path sidra lacks or underweights.
- **Resonance 14–15.** The shape error rises in every mode at RES 14–15 (LP 1.13–1.27). At RES 15 sidra's LP f0 runs 10–14 % low at FC 384–896.
- **Level vs FC.** HP rises to +1.2 dB at FC 2047; LP zig-zags at low FC.

Tools: branch `proto/89-filter-diag`.

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `filter` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [ ] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.
- [ ] The distortion stage does not regress against its pre-issue-89 18.5 snr_db because of the fitted filter amp.

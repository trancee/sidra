# Close the 6581 filter fit's last gap: stopband floor and high resonance

Type: slice
Status: closed (gap split to [95](95-m5-fit-filter-fc-mode-residual.md))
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

## Progress

### Voice range ownership (2026-12-08)

Prototype: branch `proto/92-filter-gap` (9c4054b), `prototype/92-filter-gap/README.md`.

Verdict: the filter regressed from 0.702 to 0.923 after issue 90 because dac_dc refit the voice-DAC range to 1.18 V, which the filter's free voice resistor can't absorb. With the pre-issue-90 range (2.10 V) the filter refits to 0.717. The range is a near-ridge for dac_dc's SNR (pinned 2.10 → 40.84, free → 41.50) but shapes the filter's log-PSD strongly.

Decision: the filter stage owns the range. The fit now runs dac_dc → combined → filter → dac_dc → distortion; the second dac_dc refits the levels at the filter's range and distortion keeps it.

Result: filter 0.923 → **0.704** (target 0.6, still missed); dac_dc 41.19 (met); distortion 21.27 → 19.62, above the 18.5 floor.

Remaining: the stopband floor, RES 14–15 and HP level gaps above.

### Filter shape and die resistors (2026-12-09)

Prototype: branch `proto/92-filter-shape` (2e74bd2), `prototype/92-filter-shape/README.md`.

Verdict: the remaining error is structured by FC and mode, not resonance. Removing each component of the error from the 0.707 base:

| Removed | Loss |
|---|---|
| Per-segment level errors | 0.538 |
| Per-(mode, FC) mean residual | 0.461 |
| Per-(mode, RES) mean residual | 0.680 |

The largest single block is LP at FC ≤ 512 (0.16): above ~13 kHz the oracle's stopband floors about 65–70 dB down while sidra keeps falling. HP and BP run +1.5 / +0.9 dB hot at FC 2047.

Filter-only refits with die resistors freed:

| Freed | Loss |
|---|---|
| None (control) | 0.698 |
| `bp_leak`, `lp_leak` | 0.676 |
| Gate dividers | 0.699 |
| Leaks, `hp_lp`, `hp_res`, `hp_feedback` | 0.670 |
| The above with a voice→mixer leak at −80 dB | 0.674 |

Adoption tried and dropped: adding `bp_leak`, `lp_leak` and `hp_res` to the filter stage (joint or alternating with the other ten parameters) doesn't identify them. On a synthetic truth started near the seed they are recovered only to ±10 %, and freeing them breaks the existing voice-range recovery (1.89–2.02 V vs a 1.7 V truth). A 0.03 gain on values the fit can't pin down isn't worth writing as fitted, and the filter target stays missed either way. The die resistors stay.

Closed: no die-resistor or leak path closes the gap. The FC/mode-structured residual moves to [95](95-m5-fit-filter-fc-mode-residual.md).

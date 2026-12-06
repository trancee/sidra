# Close the 6581 filter fit gap

Type: slice
Status: closed (gap split to [92](92-m5-fit-filter-stopband-resonance.md))
Label: needs-triage
Milestone: M5
Blocked by: [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

The filter stage reaches 3.04 dB log-PSD against the 0.6 target, with VCR vt 0.134, kp 2.43e-5 and n 1.04. Fitting the VCR alone can't match the cutoff curve. Check the FC DAC mapping, the resonance switches (the RES polarity question in the registry) and the integrator topology against the `filter` captures.

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `filter` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`). Moved to [92](92-m5-fit-filter-stopband-resonance.md): 0.702 against 0.6.
- [x] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

## Resolution

The filter stage went from 2.24 to 0.702 log_psd_db. It still misses 0.6, so its values stay placeholders and playback keeps the pre-fit filter.

- **Separate filter op-amp.** The resonance amp, HP summer and integrators now use their own amp (`filter_amp`), apart from the mixer and volume amp. The fit wants gain ~6.6, swing ~4 against the mixer amp's ~8–9.5 and 6. While the filter stage misses, the filter amp falls back to the fitted mixer amp, so playback matches the shared amp.
- **More fitted values.** The stage fits the VCR (vt, kp, n), the filter amp's gain and swing, the cutoff DAC's drive (`fc_volts`, ~7.5 V) and 2R leg (2R/R ~2.07), and the voice input (~200 kΩ) and resonance feedback (~31 kΩ) resistors. `voice_resistor` and `res_feedback` left `Resistors` for their own `Param`s.
- **Seeded search.** From the die and documented values the nine-parameter Nelder–Mead stalls at 0.895; it starts from the prototype's optimum (`FILTER_SEED`, 0.706).
- **NTSC.** sidra's filter and board now keep their cutoffs in hertz at any clock (`Sid::set_clock`, `Board::set_clock`, wired in `SidBank::start_audio`). The oracle's filter steps per cycle, so its NTSC cutoffs scale with the clock; the fit simulates the chip filter at the PAL step as an oracle nuisance (NTSC loss 0.779 → 0.703). Its board filter is in hertz, like ours.
- **Ruled out:** a binary RES ladder and a fixed resonance gave no gain.

Remaining gap (issue 92): the low-pass stopband at low FC (the oracle has a floor 3–5 dB above sidra's above ~13 kHz), resonance 14–15 shape, and per-segment level errors (~0.5 dB rms). The distortion stage fell from 18.5 to 12.4 snr_db with the fitted filter amp (issue 90).

Prototype: branch `proto/89-filter-diag` (`prototype/89-filter-diag/README.md`).

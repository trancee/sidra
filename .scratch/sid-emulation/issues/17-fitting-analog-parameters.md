# Fitting analog SID parameters black-box against reSIDfp

Type: grilling
Status: resolved
Blocked by: 07, 13

## Question

How are the `fitted` parameters of the SID model obtained without making T2 circular: which probe programs/signals drive the fit (filter sweeps, DAC staircases, `$D418` DC steps, combined-waveform OSC3 scans, per **SID model** and **Video standard**), which loss and optimizer, which reSIDfp settings/preset are fitted against (consistent with the pinned T2 preset), how fitting data is held out from the T2 tunes so T2 remains a real validation, how fitted values and their provenance land in the parameter registry, and how a fit is re-run reproducibly (`cargo xtask`)?

## Answer

Grilled 2026-12-01 over two rounds; all recommendations accepted.

1. **Oracle access:** a small C++ harness in `scripts/fit-oracle/`, built into `.tools/`, links libsidplayfp 2.16.1's reSIDfp through its public API only (write, read, clock, output). It drives register-level stimuli and records cycle-aligned output samples plus OSC3/ENV3 readback, so there is no drift. Determinism is checked once. ADR 0001 now notes that public-API harnesses count as black-box oracle use.
2. **Stimuli:** synthetic register-level stimuli only, grouped per **SID model** and per clock (PAL/NTSC):
   - DAC and envelope staircases, `$D418` DC steps;
   - combined-waveform OSC3 scans (ST/PS/PT/PST/noise combinations) at several frequencies;
   - filter sweeps: noise into LP/BP/HP, FC 0–2047 × resonance 0–15;
   - distortion sweeps: 1–3 voices at full scale with volume steps.
3. **Loss, stage by stage** (no global fit; each stage freezes its parameters):
   - OSC3 bit errors for combined waveforms;
   - sample L2 for DC/DAC transfer and for distortion;
   - Welch log-PSD error for the filter.
4. **Order:** (1) DAC/DC transfer, (2) combined waveforms, (3) filter cutoff and resonance, (4) 6581 distortion and saturation.
5. **Optimizer:** Rust in `cargo xtask fit`, using argmin (Nelder–Mead/LM) with fixed seeds and the real `sidra-sid` model in the loop. Oracle captures are cached in `.cache/` by content hash. No Python.
6. **Preset:** the same pinned reSIDfp 6581 preset as T2, plus reSIDfp's 8580 defaults. Chip-variation presets remain open items.
7. **Holdout:** tune audio is never used in the fit, so T2 is pure validation. When T2 fails, fix the structure or the stimuli, never a fitted value.
8. **Registry:** `xtask fit` generates `sidra-sid/src/params/fitted.rs` with exact f64 literals tagged `fitted` (source `fit:<group>`). Its header holds the oracle versions, the harness and stimulus hashes, and the loss per group. A stage that misses its target (set in the stimulus spec, derived from the T2 spread) is written but tagged `placeholder` and reported. `xtask fit --check` re-runs the fit within tolerance; it runs manually, not in `xtask verify`.

**Amendment (2026-12-02):** the open item on chip-variation presets in item 6 has since been resolved by [Chip variation presets](22-chip-variation-presets.md).

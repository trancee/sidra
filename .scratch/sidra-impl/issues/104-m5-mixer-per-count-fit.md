# Fit the 6581 mixer curve per input count without losing T2

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Issue 93 gave the 6581 mixer amp a curve per connected-input count (`DieFilter.mixer: Param<[Amp; 8]>`), but every count still carries one shared curve. The oracle's step probe shows its mixer moves with the input count more than one curve allows: −2007 when the last input leaves, −32626 when all four do.

Rounds 1–7 of issue 93 fitted the counts separately by Levenberg–Marquardt and tied EXT IN to the voices' zero level. The fit's own losses improved (distortion 25.06 against 20.91 snr_db), but T2 fell every time: median snr 8.49–10.74 against main's 13.07, lsd 3.14–4.83 against 2.82. The fitted curves sit with their swing at the lower rail (centres ~3.7 V, zero 3.67 V). Seeding from the shipped fit did not help; that start loses on the joint SNR.

## Question

Why does the fit's objective (Dac + Dc + Distortion level-matched SNR) prefer curves that T2 rejects? Find a fit objective, reference set or physical constraint under which a per-count fit improves T2.

## Leads

- Score the start candidates by a T2-like metric, or add T2 tunes' segments as references.
- Bound centres and swings away from the rails (a physical prior from the die).
- Check whether the distortion references over-weight the 6- and 7-input states.
- The EXT tie: is the oracle's EXT IN really at the voice zero, given that dac_dc then misses 40 dB?

## Sources

- Branch `proto/93-mixer-per-count`: code, the round-6 `fitted.rs`, registry variants and the `probe93` example.
- [93-m5-fit-distortion-voice-increments.md](93-m5-fit-distortion-voice-increments.md): rounds 1–8.

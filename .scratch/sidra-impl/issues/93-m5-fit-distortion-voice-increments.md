# Close the 6581 distortion fit gap: direct voice increments

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [90-m5-fit-distortion-structure.md](90-m5-fit-distortion-structure.md)

## What

Issue 90 gave the die filter a separate volume amp and a biased EXT IN, so sidra now reproduces the oracle's voice-independent mixer and volume DC offsets (including the −23 k volume step of an empty mixer). The distortion stage still misses its 40 dB target.

The remaining mismatch: a full voice routed direct raises the output by about half the oracle's increment, measured against those DC offsets. Fitting the probe and the distortion stimuli together trades one against the other, and freeing the mixer and volume feedback-resistor scales did not close the gap. This structure cannot reach 40 dB.

Candidates to investigate, each justified from the die or the schematic:

- The voice's contribution to the mixer: its input resistor and the voice DAC's output swing.
- Whether direct voices pass through a path that the DC offsets do not see.

Tools: branch `proto/90-dc-structure` (`probe90.rs` for the static probes, `fitdc90.rs` with the NM drivers for per-group SNR).

Also: the dac_dc stage's alternation of the levels (now 9-D) and the voice DC code stalls short of the truth. In `dac_dc_recovers_the_voice_dc_…` it converges 0x317 → 0x30E → 0x30C → 0x30B and holds at 65.5 dB, while the truth (0x300) holds at 103 dB. Neither more Nelder–Mead iterations nor more rounds move it, so the test's tolerance is ±0x10. A joint search (refitting the levels per code, or folding the code into the levels' search) would close it.

## Acceptance criteria

- [ ] `cargo xtask fit` meets the `distortion` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [ ] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

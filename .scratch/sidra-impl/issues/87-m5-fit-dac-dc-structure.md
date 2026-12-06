# Close the 6581 dac_dc fit gap

Type: slice
Status: done
Label: needs-triage
Milestone: M5
Blocked by: [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

The first real fit (issue 46) reached 14.3 dB SNR against the 40 dB target, and drove `voice_dc` to 0xFFF, the edge of its range. With the comparison high-pass fitted (1.206 Hz), the `dc` group peaks at ~24 dB, while the `dac` group stays near 1–2 dB. In the saw-ramp segment (ctrl 0x21), reSIDfp rises positive and decays while sidra goes negative. Find the structural difference before refitting. Candidates: the waveform DAC's sign or non-linearity, step sizes across volume, or the voice DC path.

## Acceptance criteria

- [x] `cargo xtask fit` meets the `dac_dc` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).
- [x] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

## Resolution

The fit now meets `dac_dc` at 41.0 dB (it was 14.3). There were three structural causes:

1. **The stimulus wrote `$04` twice in one cycle.** It wrote `TEST` and then `PULSE|GATE` with no clock between. The oracle acts on gate edges at write time, so it saw a release and re-attack; sidra samples per clock and never saw the gate drop. The stimulus now holds `TEST` for 20 ms. A capture test asserts that no stimulus writes a register twice in one cycle.
2. **Silent-voice DC polarity.** A silent voice sits at `voice_volts.zero`. That level must lie above the amp centre for the volume DC to move with the voice signal, as it does in the oracle. The stage also held `voice_volts` and the amp fixed, so it could not correct this. It now runs a Nelder–Mead over amp gain, swing, zero and range (`levels`), before its `voice_dc` scan. Swing is bounded by the rails (≤ min(centre, 12 V − centre)). The distortion stage reuses `levels`.
3. **Volume ladder.** The die's VOL resistors are not binary: the 7→8 step is 0.7× its neighbours. The oracle's steps are smooth, which capped the `dc` group at ~23 dB. The ladder is now binary, scaled to the MSB leg, with a test that every volume step moves the silent DC alike.

Decisions (via ask_user):
- Binary volume ladder.
- The oracle's zero wins: `voice_dc` = 0x5C1, against 0x380 from the zerolevel test program. The test was rewritten against the registry.
- Amp and voice volts come from the last met stage of [distortion, dac_dc].

Fitted values: amp gain 9.49, swing 6.0, centre 6; zero 6.96 V, range 2.13 V; output gain +5525. The old negative sign was an artifact of the wrong DC polarity, so the player no longer negates the gain.

Fit after this change: `dac_dc` 41.009 (met), combined 15.258, filter 2.242 (was 3.044), distortion 18.500 (was 8.76).

Prototype (diagnosis dumps, grid and Nelder–Mead scripts): branch `proto/87-dac-dc-diag`.

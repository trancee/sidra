# Close the 6581 distortion fit gap

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

The distortion stage reaches 8.8 dB SNR against the 40 dB target, and drove the voice zero level to −6.8 V and the op-amp gain to 1.75. Both are unphysical, so the stage is compensating for errors upstream. Revisit it after issues 87 and 89, then add physical bounds if it still drifts.

## Findings

Static probes of the oracle (silent voices, volume steps across FILT routings) showed two DC structures sidra lacked:

- **A voice-independent mixer/volume DC offset.** An empty mixer's volume step is −23 k in the oracle. sidra's volume stage shared the mixer amp, so its step was 0, and the voice zero level was inflated to make up for it, which over-drove the filter.
- **EXT IN biased off the amps' centre.** Routing EXT IN direct shifts the DC.

## Resolution

- `DieFilter` gains `vol_amp` (the volume stage is a distinct inverter with its own self-bias) and `ext_in` (EXT IN's DC bias from the board's coupling network).
- The fit's `levels` search grows from 4 to 9 axes: the mixer and volume amps' centre, gain and swing, EXT IN's bias, and the voice zero and range. The filter amp's centre stays at 6 V.
- The static routing probe joins the Distortion group. In the Dc group it cost dac_dc its target (40.7 → 24.8 dB).
- While the filter stage misses, the filter amp falls back to its pre-fit value, no longer to the mixer amp, whose centre is now fitted.

| Stage | Before | After | Target |
|---|---|---|---|
| dac_dc | 40.74 | 40.87 | 40 |
| filter | 0.702 | 0.923 (shipped pre-fit either way) | 0.6 |
| distortion | 12.39 | 16.82 | 40 |

The prototype (`probe90.rs`, `fitdc90.rs` and the Nelder–Mead drivers) is on branch `proto/90-dc-structure`. With the probe in the objective it reproduces the oracle's volume-step table, but the probe and distortion trade off: direct full-voice increments come out about half the oracle's. The 40 dB target therefore moves to [issue 93](93-m5-fit-distortion-voice-increments.md).

## Acceptance criteria

- [x] The mixer/volume DC offset and EXT IN's bias are modelled and fitted (issue 93 carries the 40 dB target).
- [ ] ~~`cargo xtask fit` meets the `distortion` target in `verification/fit-targets.toml`, so the registry picks up its fitted values (`Param::fitted_or`).~~ Moved to issue 93.
- [x] The fitted values are physically plausible, and any model change is covered by a test at an agreed seam.

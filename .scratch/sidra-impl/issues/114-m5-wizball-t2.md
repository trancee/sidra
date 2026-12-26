# M5: Wizball T2 failures

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Eight Wizball subtunes (#1, #2, #4–#9) are `[[known]]` T2 failures, all judged against vsid. They are the cluster that issue 113 C set apart: a +2 to +5 dB lsd bias at all levels.

## Diagnosis (read-only)

- **Register use.** Every subtune routes all three voices through the filter at resonance 15 (`$D417` = `$F1`/`$F7`) and sweeps the cutoff (2 k–24 k cutoff writes per 60 s). #2 and #6 use LP (`$D418` = `$1F`); #4 uses LP+BP+HP (`$7F`). The voices play pulse waveforms.
- **The references agree.** Per-octave levels of reSID, vsid and reSIDfp agree within about 1 dB in shape, except vsid on #6. sidra tilts towards 100–800 Hz (about +2.5 dB on #2).
- **The spectral centroid is low.** On #2, sidra's spectral centroid follows the sweep, but sits at 0.89 of reSIDfp's and vsid's. The ratio is the same on each solo stem (0.892/0.893/0.892), so neither level-dependent cutoff nor mixing causes it.
- **The error depends on the cutoff.** Binned by the FC11 in force (#2, v1 stem), the centroid ratio is 0.97 at FC 128–255, 0.85 at 512–767 and 0.90 at 1024–1279. The mixed-mode #4 is within 1 %.
- **Issue 108 already measured this gap.** Its noise probe put main's LP res 15 peak about 0.6 octave low at FC 640/768. Its tone probe put every build's LP res-15 resonance below the oracle's. No refit closed the gap; the `filter_high_res_max` guard (1.740) keeps it from getting worse. Wizball is the corpus case of that model gap.
- **A non-cause.** In #1 after 5.5 s, vsid is silent, reSIDfp has −89 dBFS and sidra has −105 dBFS of high-frequency floor. That is too quiet to drive the metrics.

Open question: is the gap a fit problem (parameters the filter stage cannot reach under its loss) or a model problem (the VCR or the resonance structure cannot place a res-15 LP peak where reSIDfp does at FC 512–768)?

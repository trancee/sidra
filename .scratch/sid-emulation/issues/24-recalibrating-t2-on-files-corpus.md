# Recalibrating T2 tolerances on the files/ corpus

Type: task
Status: open
Blocked by:

## Question

AFK. The tune corpus moved from `roms/` (6 tunes, all 6581) to `files/`: 24 tunes, including the 8580 tune RoboCop 3, the RSIDs Myth/Arkanoid/RoboCop/Analoque, the 2SIDs Phonky and Super Mario Bros 64, and the 3SID Acid Storm. Re-run `scripts/t2-calibrate/` on the whole corpus and update the baselines:
- a 6581 baseline against the pinned preset;
- a new 8580 baseline against reSIDfp's 8580 defaults;
- multi-SID baselines on mono mixdowns, as decided in [Multi-SID mixing and output channel layout](19-multi-sid-mixing-and-output-layout.md).

Check whether the proposed gates from [Calibrating T2 audio tolerances](13-calibrating-t2-audio-tolerances.md) still hold, and adjust them per model if they don't. Note any tune the oracles can't render (for example Supremacy, which has no clock set, and RSIDs under `sidplayfp`).

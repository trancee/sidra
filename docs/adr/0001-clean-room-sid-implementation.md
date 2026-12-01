# Clean-room implementation; reSID(fp) is a test oracle only

reSID/reSIDfp and VICE are the most accurate SID/C64 emulations available, but they are GPL. We implement the SID and C64 core clean-room from hardware documentation and published research, and use reSID(fp)/VICE only as a **Reference oracle** (rendered output, test programs) — no code is ported or translated. This keeps the project's licence open and forces the model to be justified by hardware evidence rather than by another emulator's choices.

## Consequences

- Contributors must not read reSID(fp) source while writing equivalent modules; papers, schematics, die analyses and measurements are fair game.
- Where research only exists as an emulator's source code, the fact must be re-derived or verified against hardware recordings before use.

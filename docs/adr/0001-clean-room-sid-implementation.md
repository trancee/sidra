# Clean-room implementation; reSID(fp) is a test oracle only

reSID/reSIDfp and VICE are the most accurate SID/C64 emulations available, but they are GPL. We implement the SID and C64 core clean-room from hardware documentation and published research, and use reSID(fp)/VICE only as a **Reference oracle** (rendered output, test programs) — no code is ported or translated. This keeps the project's licence open (`MIT OR Apache-2.0`).

## Consequences

- Contributors must not read reSID(fp) source while writing equivalent modules; papers, schematics, die analyses and measurements are fair game.
- Hardware figures quoted as facts in READMEs, tickets or docs of GPL projects (e.g. VICE testprogs) may be used with citation; their files, tables and code are never copied or vendored.
- With no access to real hardware, numeric analog parameters (filter, DAC transfer, combined waveforms) may be **fitted black-box against an oracle's output** (rendered audio, register readback). The model's *structure* must still be justified by die/schematic evidence, and every such value is tagged `fitted` in the parameter registry.
- As a consequence, analog accuracy is claimed only relative to reSIDfp, not to hardware.

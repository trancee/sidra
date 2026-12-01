# Map: Cycle-exact C64 SID emulation

Label: wayfinder:map

## Destination

A hand-off **spec** (`.scratch/sid-emulation/spec.md`) for a Rust library + CLI that emulates a cycle-exact C64 **Host machine** and a reSID-class **SID** (6581 first, then 8580) well enough to play every **PSID** and **RSID** in `roms/` (and HVSC at large), with architecture, accuracy targets and a verification plan fixed. The map is done when nothing is left to decide before implementation starts.

## Notes

- Domain: C64 hardware emulation (6510, PLA, CIA 6526, VIC-II timing, SID 6581/8580) and digital audio (resampling, real-time output).
- Plan, don't do: tickets produce decisions, not emulator code. Prototypes may be throwaway Rust spikes.
- Language: **Rust**. Shape: library crate(s) + CLI (real-time audio and offline WAV render).
- Emulation boundary: full cycle-exact C64 (6510 incl. illegal opcodes, PLA, 2×CIA, VIC-II timing/IRQ/badlines without video output, real KERNAL/BASIC from `roms/`).
- SID fidelity: cycle-exact, both models, 6581 prioritised (all local tunes are PAL/6581).
- File support: PSID v1–v4 + RSID, 2SID/3SID, PAL/NTSC, BASIC flag. Song length: default duration + optional HVSC `Songlengths.md5`.
- Clean-room: see `docs/adr/0001-clean-room-sid-implementation.md`. reSIDfp/VICE are **Reference oracles** only.
- Vocabulary: `GLOSSARY.md`. Local docs: `docs/` (64doc, 65xx_ins/ill, C64PRG10, SID_file_format, vic-ii).
- Skills to consult: `grilling` + `domain-modeling` for HITL tickets, `research` for research tickets, `prototype` for prototypes, `tdd` when shaping the verification plan.
- Tracker: local markdown; tickets in `issues/`, research findings on local `research/<name>` branches (repo has no remote yet, so branches are not pushed).

## Decisions so far

<!-- one line per closed ticket: [title](issues/NN-slug.md): gist -->

## Not yet specified

- **Performance budget**: real-time headroom target (e.g. ≥N× real time on a laptop for 3SID), and whether a lower-fidelity fast mode is wanted. Depends on scheduling and SID model choices.
- **Multi-SID mixing and panning**: stereo layout for 2SID/3SID, per-chip models within one tune, output gain staging.
- **Chip variation**: whether individual 6581 sample-to-sample variance (filter curve, DAC, combined waveforms) is user-selectable, and how presets are sourced.
- **Spec-to-tickets slicing**: how the finished spec splits into implementation milestones (likely: CPU → bus/PLA → CIA → VIC timing → PSID driver → SID voice → SID filter → RSID boot → CLI), and the acceptance gate per milestone.
- **CLI UX details**: subtune selection, seeking/fast-forward, metadata display, output device selection.
- **Songlength handling**: where the HVSC database is found, MD5 variant (old/new), behaviour when absent.

## Out of scope

- Video output / rendering the VIC-II picture; only its bus timing and interrupts are emulated.
- Compute's Sidplayer MUS files.
- GUI player.
- Disk drive, tape, and cartridge emulation beyond what RSID boot needs.

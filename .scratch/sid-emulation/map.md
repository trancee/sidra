# Map: Cycle-exact C64 SID emulation

Label: wayfinder:map

## Destination

A hand-off **spec** (`.scratch/sid-emulation/spec.md`) for a Rust library + CLI that emulates a cycle-exact C64 **Host machine** and a reSID-class **SID** (6581 first, then 8580) well enough to play every **PSID** and **RSID** in `roms/` (and HVSC at large), with architecture, accuracy targets and a verification plan fixed. The map is done when nothing is left to decide before implementation starts.

## Notes

- Domain: C64 hardware emulation (6510, PLA, CIA 6526, VIC-II timing, SID 6581/8580) and digital audio (resampling, real-time output).
- Plan, don't do: tickets produce decisions, not emulator code. Prototypes may be throwaway Rust spikes.
- Language: **Rust** (final), decided in [Implementation language: MoonBit vs Rust vs alternatives for native + WASM artifacts](issues/10-implementation-language-for-wasm.md). Shape: platform-agnostic core library + native CLI (real-time audio and offline WAV render) + browser WASM player (AudioWorklet), all first-class.
- Emulation boundary: full cycle-exact C64 (6510 incl. illegal opcodes, PLA, 2×CIA, VIC-II timing/IRQ/badlines without video output, real KERNAL/BASIC from `roms/`).
- SID fidelity: cycle-exact, both models, 6581 prioritised (all local tunes are PAL/6581).
- File support: PSID v1–v4 + RSID, 2SID/3SID, PAL/NTSC, BASIC flag. Song length: default duration + optional HVSC `Songlengths.md5`.
- Clean-room: see `docs/adr/0001-clean-room-sid-implementation.md`. reSIDfp/VICE are **Reference oracles** only.
- Vocabulary: `GLOSSARY.md`. Local docs: `docs/` (64doc, 65xx_ins/ill, C64PRG10, SID_file_format, vic-ii).
- Skills to consult: `grilling` + `domain-modeling` for HITL tickets, `research` for research tickets, `prototype` for prototypes, `tdd` when shaping the verification plan.
- Tracker: local markdown; tickets in `issues/`, research findings on local `research/<name>` branches (repo has no remote yet, so branches are not pushed).

## Decisions so far

<!-- one line per closed ticket: [title](issues/NN-slug.md): gist -->

- [Rust audio stack and resampling from the SID clock](issues/04-rust-audio-and-resampling.md): cpal + hound + rtrb (all MIT/Apache); two-stage resampling (fixed ÷8 FIR, then rubato sinc); audio device is the master clock, no drift correction in v1. Native path; browser path still to decide.
- [Reference oracles: obtaining and using VICE testprogs and reSIDfp renders](issues/05-reference-oracles.md): VICE testprogs signal pass/fail via `$D7FF` exit codes (167 SID tests carry real-chip OSC3/ENV3 values); render with `sidplayfp --delay=0` (built from source) or VICE 3.10 `-soundrecdev wav` / `-sounddev dump`; cache test assets, don't vendor.
- [Host machine timing: what cycle-exact C64 behaviour SID playback depends on](issues/02-host-machine-timing.md): `docs/` covers per-cycle 6510 bus access, badlines, sprite DMA and raster IRQs; gaps (CLI/SEI/branch IRQ delay, old vs new CIA IRQ cycle, ICR races, unstable opcodes under DMA, `$01` power-on/fade, RAM pattern) filled from NESdev + VICE testprog docs. Note `65xx_ins.txt` duplicates `64doc.txt` and `SID_file_format.txt` swaps NTSC cycle counts.
- [SID chip internals: what must be modelled for cycle-exact 6581/8580](issues/01-sid-chip-internals.md): digital logic (oscillator, noise, pulse, sync/ring, test bit, ADSR incl. delay bug, read-back) is documented clean-room at gate level via the die-derived SID_schematics wiki + datasheet + Yannes; 6581 = non-linear DACs, big DC offset, distorting per-chip filter; 8580 = near-linear, clock-dependent cutoff; analog/timing parameters need measurement data.
- [SID file player environment: how PSID and RSID tunes are set up and driven](issues/03-sid-file-player-environment.md): PSID sets `$01` per call address, init A=subtune−1, play from raster or CIA1 TA IRQ per speed bit, driver in free pages; RSID start state = cold-reset KERNAL rev 2/3 (default rev 3); HVSC spec v5 supersedes our `docs/SID_file_format.txt`; local tunes need `$36` banking (Cybernoid), exact CIA latches (Wizball), real KERNAL IRQ + in-init digis (RoboCop). PSID driver IRQ details (I flag, ack order, raster line) still to decide.
- [SID measurement data: clean-room sources for parameters only known from measurement](issues/11-sid-measurement-data-sources.md): licence-clear facts exist (mostly VICE testprog readmes) for open-bus/noise/waveform-0 fade, DAC zero level, envelope timing, and the 8580 "write delay" is really an OSC3 sampling-phase effect; no clean data for 6581 distortion, 8580 filter, output polarity, ~16 Hz HP or full combined waveforms; a capture rig (socketed 6581/8580, DC-coupled pin-27 tap, ADC, logic analyser) could fill them as CC0.
- [Verification strategy: what "accurate" means and how it is gated](issues/08-verification-and-acceptance.md): T0 exact register-write stream vs VICE dump (60 s per subtune), T1 100% exitcode suites (Lorenz/CPU/CIA/IRQ/SID, both CIA and SID models), T2 audio within reSID-vs-reSIDfp spread against one pinned 6581 preset; T3 hardware optional; cached testprogs, metrics-only goldens, one local verify command.
- [Implementation language: MoonBit vs Rust vs alternatives for native + WASM artifacts](issues/10-implementation-language-for-wasm.md): **Rust final; WASM browser player first-class** alongside native CLI; MoonBit runner-up (~0.9× Rust native, ~0.87× on V8 wasm-gc, but relaxed-SSPL compiler, no audio ecosystem, 5× slow under wasmtime); Zig fast but pre-1.0 churn; C/Emscripten fallback; AssemblyScript, Kotlin/Wasm, TinyGo, Grain dropped.
- [Emulation scheduling architecture: how components are clocked and connected](issues/06-emulation-scheduling-architecture.md): φ2 cycle-stepped machine with per-cycle CPU state machine and catch-up SID; wired-OR IRQ/NMI/BA; static-dispatch bus with SID map and test `$D7FF`; single-threaded pull-driven core; bit-identical native vs WASM (ADR 0002); VICE-like power-on state; real KERNAL rev 3 cold boot for every tune; one u64 cycle time base.
- [Crate layout, public API and CLI surface](issues/09-crate-layout-and-public-api.md): project `sidra`; crates cpu/sid/sidfile/machine/player (`no_std`+alloc) + cli + web + xtask; ROMs supplied by caller, never embedded; hand-rolled two-stage resampler in player (rubato dropped); `Player::load/render/seek` API; CLI `play/render/info/dump/test`; `cargo xtask verify`; MIT OR Apache-2.0; edition 2024, stable only.
- [Sourcing measurement-only SID parameters under the clean-room rule](issues/12-sourcing-measurement-only-parameters.md): no hardware; die-structured models with numeric params fitted black-box to reSIDfp output (ADR 0001 amended), facts from GPL READMEs usable with citation; provenance-tagged parameter registry; analog accuracy claimed vs reSIDfp only; licence outreach for existing datasets.
- [SID model architecture: structure and parameterisation of the 6581/8580 model](issues/07-sid-model-architecture.md): per-cycle digital + analog evaluation in catch-up; per-chip tables built at construction (own exp/tanh); 6581 die-structured NMOS op-amp/VCR SVF, 8580 near-linear SVF with clock-dependent cutoff; integer digital / `f64` analog / `f32` out; one `Sid` struct with runtime model enum; separate per-chip board stage, mixing in player; const-data parameter registry regenerated by `xtask fit`; EXT IN grounded.
- [Calibrating T2 audio tolerances](issues/13-calibrating-t2-audio-tolerances.md): reSID-vs-reSIDfp spread measured over all 33 local subtunes (`scripts/t2-calibrate/`, baseline `spread-6581.csv`); gate per subtune = SNR ≥ spread−3 dB, LSD ≤ spread+0.5 dB, envelope ≤ spread+1 dB; oracles pinned to source-built sidplayfp 2.16.2/libsidplayfp 2.16.1; reSIDfp renders are non-deterministic (~−55 dB) and run ~218 ppm fast, so compare with drift correction, never by hash.
- [PSID driver timing contract](issues/14-psid-driver-timing-contract.md): HVSC v5 normative; own clean-room 1-page driver in free pages (fallback `$0400`), both `$0314`/`$FFFE` vectors, ack-before-play; init SEI/A=song−1, no timeout; raster line 0 or CIA1 TA; subtune = cold-boot snapshot restore; T0 allows one per-subtune start offset; spec wins over vsid via recorded exemptions.
- [Browser player shape](issues/15-browser-player-shape.md): wasm core directly in the AudioWorklet via plain C-ABI exports (spike ~60× headroom); wasm-bindgen main-thread wrapper exposing scriptable `window.sidra` API (load/play/pause/stop/setSubtune/state), GUI just one client; picker/drag-drop/`?sid=` URL; Worker+SAB only as fallback; Chrome automated, Firefox/Safari manual.
- [Requesting licences for existing SID measurement datasets](issues/16-requesting-dataset-licences.md): four CC0/CC-BY requests drafted for public channels (combined-waveform samplers, VICE #1887, Lankila fc-curves, reDIP-SID); held unsent by user choice; fitted model stays the baseline.
- [Fitting analog SID parameters black-box against reSIDfp](issues/17-fitting-analog-parameters.md): public-API C++ reSIDfp harness (ADR 0001 amended) captures synthetic register stimuli per model/clock; staged fit DAC → combined waveforms → filter → distortion with per-stage losses, Rust argmin in `xtask fit`; never fit on tune audio; generated `fitted.rs`, misses tagged `placeholder`.
- [Performance budget: real-time headroom](issues/18-performance-budget-and-headroom.md): spike 26×/13× native, ~6× worklet, 3SID fails a 6×-throttle phone proxy; budget native ≥20× 1SID / ≥10× 3SID, worklet ≥2× + p99 < quantum; explicit `Fidelity::Fast` (analog every 4th cycle, suggested never auto); Worker+SAB dropped; lock-step SIDs + shared tables required.
- [Multi-SID mixing and output channel layout](issues/19-multi-sid-mixing-and-output-layout.md): 1–15 lock-step SIDs (budget ≤3); always-stereo interleaved `render`; v5 panning hints honoured per spec tables (v3/v4 Standard), static per-channel normalisation, per-chip model + stems; CLI `--mono`/`--stems`, dump chip column; multi-SID T0 on merged stream, T2 on mono mixdown, pinned HVSC multi-SID set in `.cache/`.

## Not yet specified

- Optional dataset licence outreach: send the held drafts if/when the user chooses; a granted licence would let measured data replace fitted parameters for 6581 combined waveforms / cutoff variance.


- **Chip variation**: whether 6581 chip-to-chip variance (filter curve, DAC, combined waveforms) is user-selectable as presets; with no hardware, presets could only come from licensed datasets or additional reSIDfp curve settings.
- **Spec-to-tickets slicing**: how the finished spec splits into implementation milestones (likely: CPU → bus/PLA → CIA → VIC timing → PSID driver → SID voice → SID filter → RSID boot → CLI), and the acceptance gate per milestone.
- **CLI UX details**: interactive controls during `sidra play` (subtune switching, seeking keys), metadata display, output device selection, config file.
- **Songlength handling**: where the HVSC database is found, MD5 variant (old/new), behaviour when absent.


## Out of scope

- Video output / rendering the VIC-II picture; only its bus timing and interrupts are emulated.
- Compute's Sidplayer MUS files.
- Native desktop GUI player (the browser player is in scope; see Crate layout decision).
- Disk drive, tape, and cartridge emulation beyond what RSID boot needs.
- T3 real-hardware recording comparison: no hardware and no licence-clear recordings; ruled out in [Sourcing measurement-only SID parameters under the clean-room rule](issues/12-sourcing-measurement-only-parameters.md).
- PlaySID extended digi registers (`$D41D`+) for psidSpecific tunes: PlaySID-only extension, not real C64 hardware; ruled out in [PSID driver timing contract](issues/14-psid-driver-timing-contract.md).
- Worker + SharedArrayBuffer browser fallback: adds no CPU headroom; ruled out in [Performance budget: real-time headroom](issues/18-performance-budget-and-headroom.md).
- FM OPL (SFX Sound Expander) tunes, HVSC v5 flag bit 11: not SID emulation; such tunes are rejected with a clear error. Ruled out in [Multi-SID mixing and output channel layout](issues/19-multi-sid-mixing-and-output-layout.md).

# sidra: hand-off specification

Status: draft for review (2026-12-02)
Source: the [map](map.md) and its resolved tickets in [`issues/`](issues/), the [glossary](../../GLOSSARY.md) and the ADRs in [`docs/adr/`](../../docs/adr/).

`sidra` is a Rust library, native CLI and browser WASM player that emulates a cycle-exact C64 **Host machine** and a reSID-class **SID** (6581 and 8580) well enough to play every **PSID** and **RSID** **SID file** in `files/` and in HVSC at large.

How to read this document:

- The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are normative.
- Each requirement links the ticket that decided it. The ticket's `## Answer` (with its amendments) is the authority. Where a later ticket supersedes an earlier one, this spec follows the later ticket and says so.
- Domain terms are those of the [glossary](../../GLOSSARY.md). They are bold on first use.
- This spec makes no new decisions. Contradictions and gaps found while writing it are listed in [Spec review notes](#7-spec-review-notes), not resolved.

---

## 1. Goals and non-goals

### 1.1 Goals

- G1. Emulate a full cycle-exact C64 **Host machine**: 6510 with illegal opcodes, PLA, 2×CIA, VIC-II timing, IRQs and badlines (no video output), booted from real **System ROMs**. See the [map](map.md) and [Host machine timing](issues/02-host-machine-timing.md).
- G2. Emulate both **SID models** cycle-exactly. The 6581 comes first, because most local **Tunes** are PAL/6581. See [SID chip internals](issues/01-sid-chip-internals.md).
- G3. Play PSID v1–v5 and RSID files with 1–15 SIDs, PAL/NTSC and the BASIC flag. See [SID file player environment](issues/03-sid-file-player-environment.md) and [Multi-SID mixing and output channel layout](issues/19-multi-sid-mixing-and-output-layout.md).
- G4. Ship three first-class artifacts from one platform-agnostic core:
  - the library;
  - a native CLI (real-time play and offline WAV render);
  - a browser WASM player (AudioWorklet).

  See [Implementation language](issues/10-implementation-language-for-wasm.md) and [Crate layout, public API and CLI surface](issues/09-crate-layout-and-public-api.md).
- G5. Make the same output on every target: it MUST be bit-identical for the same input, settings and seed. See [ADR 0002](../../docs/adr/0002-bit-identical-output-across-targets.md).
- G6. Gate accuracy with **Verification tiers** T0–T2 against pinned **Reference oracles**. See [Verification strategy](issues/08-verification-and-acceptance.md).

### 1.2 Accuracy claim

Digital and timing behaviour is claimed to be hardware-accurate, backed by VICE real-hardware tests (T0 and T1). Analog behaviour is claimed to match reSIDfp within T2 tolerance only. It is not verified against hardware. See [Sourcing measurement-only SID parameters under the clean-room rule](issues/12-sourcing-measurement-only-parameters.md).

### 1.3 Non-goals and out of scope

These are out of scope; each links the ticket that ruled it out (see the [map](map.md)).

- Video output, or rendering the VIC-II picture. Only VIC-II bus timing and interrupts are emulated.
- Compute's Sidplayer MUS files.
- A native desktop GUI player. The browser player is in scope.
- Disk drive, tape and cartridge emulation beyond what RSID boot needs.
- T3 real-hardware recording comparison: there is no hardware and no licence-clear recordings exist. See [Sourcing measurement-only SID parameters](issues/12-sourcing-measurement-only-parameters.md).
- PlaySID extended digi registers (`$D41D` and up) for psidSpecific tunes. See [PSID driver timing contract](issues/14-psid-driver-timing-contract.md).
- A Worker + SharedArrayBuffer browser fallback. See [Performance budget](issues/18-performance-budget-and-headroom.md).
- FM OPL (SFX Sound Expander) tunes, HVSC v5 flag bit 11. These tunes MUST be rejected with a clear error. See [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md).
- A WASI CLI target. See [Implementation language](issues/10-implementation-language-for-wasm.md).
- An 8580 digiboost option, and EXT IN input (it is grounded). See [SID model architecture](issues/07-sid-model-architecture.md).
- Manual pan override in v1; `--mono` is the only override. See [CLI UX details](issues/21-cli-ux-details.md).
- Automatic **Chip preset** choice per tune. See [Chip variation presets](issues/22-chip-variation-presets.md).
- Network fetching of song-length databases. See [Songlength handling](issues/20-songlength-handling.md).

---

## 2. Architecture and crates

### 2.1 Workspace

Source: [Crate layout, public API and CLI surface](issues/09-crate-layout-and-public-api.md).

| Crate | Responsibility | `no_std` + `alloc` |
|---|---|---|
| `sidra-cpu` | 6510 per-cycle state machine | yes |
| `sidra-sid` | 6581/8580 digital and analog model, board stage, parameter registry | yes |
| `sidra-sidfile` | PSID/RSID parser, `Songlengths.md5` | yes |
| `sidra-machine` | bus, PLA, CIA, VIC timing, **PSID driver**, boot | yes |
| `sidra-player` | high-level API, resampler, multi-SID mixing | yes |
| `sidra-cli` | native CLI (cpal, hound, clap) | no |
| `sidra-web` | wasm-bindgen main-thread wrapper and AudioWorklet glue | no |
| `xtask` | `verify`, `fit` | no |

- The core crates (cpu, sid, sidfile, machine, player) MUST NOT have platform dependencies.
- The licence MUST be `MIT OR Apache-2.0`. The toolchain is Rust edition 2024, stable only.
- **System ROMs** MUST be supplied by the caller as bytes. They MUST NOT be embedded or redistributed.
- The core MUST be single-threaded and pull-driven, with no threads inside it. See [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).

### 2.2 Public API

Sources: [Crate layout](issues/09-crate-layout-and-public-api.md), [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md), [Chip variation presets](issues/22-chip-variation-presets.md), [Performance budget](issues/18-performance-budget-and-headroom.md).

```text
SidFile::parse(&[u8])
  → Player::new(roms, config)
  → player.load(&tune, subtune)
  → player.render(&mut [f32]) -> frames     // interleaved stereo L,R
  + player.seek(time), optional observer, per-chip mono output (stems)
```

`config` MUST cover:

- sample rate;
- **SID model** per chip and **Video standard** overrides;
- chip revisions (CIA, VIC);
- seed;
- T0/T1 debug features: the observer and the `$D7FF` exit-code register;
- `chip_preset[chip] = { filter, combined }`;
- `Fidelity::{Full, Fast}`;
- a song-length override.

`render` MUST always produce interleaved stereo. The API MUST also expose each chip's mono output before panning, as a **Stem**.

### 2.3 Clocking, signals and time base

Source: [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).

- The machine MUST step strictly per φ2 cycle. VIC (BA/AEC), CPU, both CIAs and the `$01` port advance every cycle.
- The SID MUST be catch-up clocked to the current cycle before any SID read or write and at every audio-buffer boundary. The result MUST be output-equivalent to ticking it every cycle.
- IRQ (VIC + CIA1) and NMI (CIA2 + RESTORE, edge-triggered) MUST be wired-OR lines in a per-cycle signal struct. BA from the VIC stalls the CPU on its next read cycle.
- One u64 φ2 cycle counter since power-on MUST drive scheduling, SID catch-up, the observer and seeking. Seeking and fast-forwarding mean running with audio muted.
- The observer MUST emit the `(cycle, addr, value)` SID-write stream, and optionally all I/O. It MUST cost nothing when disabled.

### 2.4 Determinism (ADR 0002)

Sources: [ADR 0002](../../docs/adr/0002-bit-identical-output-across-targets.md), [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md), [Crate layout](issues/09-crate-layout-and-public-api.md).

- Output for a given SID file, **Subtune**, settings and seed MUST be bit-identical on native and WASM targets.
- The core MUST NOT use:
  - wall-clock or other host-dependent state;
  - unseeded randomness;
  - FMA contraction;
  - platform `libm` transcendental functions.

  exp/tanh-style curves MUST come from our own approximations or tables.
- Both resampler stages MUST be hand-rolled, so that we own the arithmetic. This supersedes the `rubato` choice in [Rust audio stack and resampling](issues/04-rust-audio-and-resampling.md).
- ADR 0002 applies separately to each **Fidelity** setting: Fast MUST also be bit-identical across targets. See [Performance budget](issues/18-performance-budget-and-headroom.md).
- Fade-out is off by default, partly to keep output identical across targets. See [Songlength handling](issues/20-songlength-handling.md).

### 2.5 Clean-room rule (ADR 0001)

Sources: [ADR 0001](../../docs/adr/0001-clean-room-sid-implementation.md), [Sourcing measurement-only SID parameters](issues/12-sourcing-measurement-only-parameters.md), [Fitting analog SID parameters](issues/17-fitting-analog-parameters.md).

- The SID and C64 core MUST be implemented clean-room from hardware documentation and published research. Contributors MUST NOT read reSID(fp) or VICE source while writing equivalent modules.
- reSIDfp and VICE are **Reference oracles** only: we use their rendered output, register readback and test programs.
- Hardware figures quoted in READMEs, tickets or docs of GPL projects MAY be used, with a citation. Their files, tables and code MUST NOT be copied or vendored.
- Numeric analog parameters MAY be fitted black-box against oracle output. The model's *structure* MUST be justified by die or schematic evidence.
- A harness that links an oracle library only through its public API counts as black-box use. It lives in `scripts/` and is never part of sidra.
- VICE's PSID driver bytes MUST NOT be copied. See [PSID driver timing contract](issues/14-psid-driver-timing-contract.md).
- Off-limits prior art includes zinc64 and resid-rs, which are GPL. See [Implementation language](issues/10-implementation-language-for-wasm.md).

---

## 3. Per-subsystem requirements

### 3.1 6510 CPU (`sidra-cpu`)

Sources: [Host machine timing](issues/02-host-machine-timing.md), [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).

- The CPU MUST be a per-cycle state machine in which each step performs exactly one bus access. This covers dummy reads, RMW double-writes, and RDY being ignored on writes, following the per-cycle tables in `docs/64doc.txt`. Note that `65xx_ins.txt` is a CRLF duplicate of `64doc.txt`.
- It MUST implement all illegal opcodes. ANE/LXA (magic constant) and SHA/SHX/SHY/TAS (`&(H+1)` drop-off) MUST react to VIC DMA (RDY) timing.
- Interrupt timing MUST:
  - poll at the end of the penultimate cycle;
  - delay by one instruction after CLI/SEI/PLP, but not after RTI;
  - delay IRQ/NMI by one instruction after a taken branch that doesn't cross a page;
  - choose the vector after cycle 4, so that BRK hijacking works;
  - use 7-cycle interrupt sequences.

  Sources: nesdev (Visual6502-derived) and VTP `interrupts/branchquirk`.
- IRQ recognition during DMA MUST match the real-hardware `irqdma` dumps.

### 3.2 Bus, PLA and `$01` port (`sidra-machine`)

Sources: [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md), [Host machine timing](issues/02-host-machine-timing.md).

- There MUST be one concrete C64 bus with static dispatch.
- PLA banking MUST be driven from `$01`, with EXROM/GAME fixed high (no cartridges).
- I/O in `$D000–$DFFF` MUST be dispatched by page.
- A SID mapping table MUST cover the `$D400–$D7FF` mirrors and the multi-SID addresses: `$Dxx0`, from v3/v4/v5 headers, including `$D500` and `$DE00`–`$DFE0`. See [SID file player environment](issues/03-sid-file-player-environment.md).
- A test-only `$D7FF` exit-code register MUST be available, enabled by config. See [Reference oracles](issues/05-reference-oracles.md).
- `$01` MUST power on with DDR = DATA = 0, which the pull-ups read as `$17`. Unused bits 6–7 MUST fade over time; Boot_Zak_v2.sid depends on this.

### 3.3 CIA 6526/6526A

Source: [Host machine timing](issues/02-host-machine-timing.md).

- The CIA model MUST be selectable per chip as a runtime enum: 6526 or 6526A/8521. See [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).
- The old 6526 MUST raise IRQ one cycle later than the 6526A.
- ICR-read/timer-B races and NMI-ack timing MUST follow the per-model real-machine evidence in VICE `CIA/*` and `interrupts/cia-int`.
- Latch writes MUST behave exactly. Wizball's play routine rewrites the CIA1 TA latch 4× per frame. See [SID file player environment](issues/03-sid-file-player-environment.md).

### 3.4 VIC-II timing (headless)

Sources: [Host machine timing](issues/02-host-machine-timing.md), [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).

- Supported VIC-II revisions MUST be 6569 (PAL), 6567R8 and 6567R56A (NTSC), selected by a runtime enum.

  | Video standard | Clock | Lines × cycles | Cycles per frame |
  |---|---|---|---|
  | PAL 6569 | 985.248 kHz | 312 × 63 | 19 656 |
  | NTSC 6567R8 | 1022.7 kHz | 263 × 65 | 17 095 |
  | NTSC 6567R56A | — | 262 × 64 | — |

- The VIC MUST run headless and MUST implement:
  - the badline condition, with 40–43 stolen cycles;
  - BA going low 3 cycles ahead;
  - sprite DMA;
  - the raster IRQ at cycle 0 (on line 0 at cycle 1);
  - DMA delay and refresh,

  as described in `docs/vic-ii.txt`. Badlines change the CPU budget and add digi jitter.
- VIC timing is verified through T0, not screenshot tests. See [Verification strategy](issues/08-verification-and-acceptance.md).

### 3.5 Power-on state and boot

Sources: [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md), [SID file player environment](issues/03-sid-file-player-environment.md), [PSID driver timing contract](issues/14-psid-driver-timing-contract.md).

- The **Power-on state** defaults MUST mirror VICE x64sc, as documented: RAM init pattern, `$01` bit 6–7 fade timing, and CIA/VIC reset state. They MUST be overridable parameters.
- RAM MUST be randomised only when an explicit seed is given.
- Every Tune, PSID or RSID, MUST start from a real KERNAL rev 3 cold boot to the BASIC idle loop (`READY.`). Only then is the tune loaded and handed to the PSID driver or the RSID entry point.
- KERNAL rev 1 MUST NOT be the default: it differs (TA `$411B`, no PAL/NTSC detection).
- A **Subtune** change MUST be a full cold boot. It is implemented as a deterministic restore of a snapshot taken after the KERNAL boot, and MUST be bit-identical to a real boot. See [PSID driver timing contract](issues/14-psid-driver-timing-contract.md) and [Spec review notes](#7-spec-review-notes).

### 3.6 SID file parsing (`sidra-sidfile`), including v5

Sources: [SID file player environment](issues/03-sid-file-player-environment.md), [PSID driver timing contract](issues/14-psid-driver-timing-contract.md), [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md), [Songlength handling](issues/20-songlength-handling.md).

- The normative format is HVSC SID file format v5 (2026-10-09). A copy MUST go in `docs/` with its source URL, and `docs/SID_file_format.txt` MUST be marked superseded. The old file has errata: the speed-wrap off-by-one, cross-standard CIA substitution for VBI tunes, and swapped NTSC 17045/17095 numbers.
- PSID v1–v5 and RSID MUST be parsed.
  - v3/v4 `+7A`/`+7B` map to `$Dxx0` (even `$42–$7E` or `$E0–$FE`).
  - v5 multiSidConfig (2–15 SIDs) MUST be supported.
- **SID model** per chip:
  - v3/v4 use per-chip bits, and "unknown" means SID 1's model.
  - v5 uses bits 4–5 for all chips.

  See [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md).
- The v5 panning hints (flags bits 6–9) MUST be parsed.
- Tunes with flag bit 11 (FM OPL) MUST be rejected with a clear error.
- The v5 embedded song-length table (flags bit 10; 4 BCD bytes `MM SS 0m mm` per subtune at the end of the file) MUST be parsed and then stripped from the payload.
  - A malformed table (bad BCD, or the file is too short) MUST still be stripped; the entry is marked unknown, a warning is issued, and the file is accepted.
- RSIDs with load, play or speed ≠ 0 MUST be rejected. See [SID file player environment](issues/03-sid-file-player-environment.md).
- **Speed bit index:** `min(s−1, 31)` for v2+ with psidSpecific clear; `(s−1) mod 32` for v1 or psidSpecific set. The index and cross-standard substitution MUST follow v5.

### 3.7 PSID driver

Sources: [PSID driver timing contract](issues/14-psid-driver-timing-contract.md), with background in [SID file player environment](issues/03-sid-file-player-environment.md).

- **Code:** the driver MUST be our own clean-room 6502 code, about one page long.
- **Placement:**
  - It goes in a free page given by `startPage`/`pageLength`.
  - If `startPage` = 0, use the highest free page in `$0400–$CFFF` outside the image.
  - If `startPage` = `$FF`, use page `$0400` and log a warning.
- **Vectors:**
  - Both `$0314/5` and RAM `$FFFE/F` MUST point to the driver's IRQ handler.
  - The NMI vectors `$0318` and `$FFFA` MUST point to an RTI.
- **IRQ handler**, in this order:
  1. save the registers;
  2. acknowledge the IRQ source;
  3. set `$01` for the play address;
  4. `JSR play`;
  5. restore everything and `RTI`.
- **`$01` rule:** before every call (init and play separately) set `$01` from the called address:

  | Called address | `$01` |
  |---|---|
  | `< $A000` | `$37` |
  | `< $D000` | `$36` |
  | `$D000–$DFFF` | `$34` |
  | `≥ $E000` | `$35` |

  See [SID file player environment](issues/03-sid-file-player-environment.md).
- **Init:**
  - Call it with SEI, A = song−1, X = Y = 0, and the stack as the boot left it.
  - Acknowledge pending IRQs first, and set `$01` from the init address.
  - There is no timeout.
  - Arm play IRQs only after init returns.
  - Output from init itself (such as digis) MUST still be rendered.
  - Log a diagnostic if init is still running after 1 s of emulated time.
  - If play = 0, leave the tune's own IRQ setup alone.
- **Triggers:**
  - **VBI:** a VIC raster IRQ on line 0. CIA1 TA keeps running with its IRQ masked. See [SID file player environment](issues/03-sid-file-player-environment.md).
  - **CIA:** CIA1 timer A in continuous mode, latch `$4025` (PAL) or `$4295` (NTSC), acknowledged by reading `$DC0D`.
  - Stop the other timers with their latches at `$FFFF`. Set `$02A6` from the clock flag. See [SID file player environment](issues/03-sid-file-player-environment.md).
- **psidSpecific:** implement its speed and clock semantics. The extended digi registers are out of scope.
- **Spec vs VICE:** where VICE vsid differs from the HVSC spec, the spec wins, and each affected tune MUST be recorded as a T0 exemption.

### 3.8 RSID start-up

Sources: [SID file player environment](issues/03-sid-file-player-environment.md), [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).

- The start state MUST be exactly the cold-reset state of KERNAL rev 3:
  - raster `$137` with its IRQ not enabled (`$D011=$9B`, `$D012=$37`);
  - CIA1 TA at 60 Hz with its IRQ on;
  - `$01=$37` and `$0314=$EA31`;
  - `$02A6` from VIC detection.
- Boot the real KERNAL, then load the image. Start with a `SYS`-style entry: `$030C` = song−1, `$01=$37`.
- For BASIC-flag tunes: set the BASIC pointers, set `$030C`, then `RUN`.
- The corpus exercises these cases:
  - RoboCop songs 1–5 install a raster IRQ via `$0314` that exits through KERNAL `$EA7E`;
  - RoboCop songs 6–7 play `$D418` samples from a busy loop inside init, while the KERNAL IRQ keeps running;
  - Analoque has its second SID at `$D500`.

### 3.9 SID digital part (`sidra-sid`)

Sources: [SID chip internals](issues/01-sid-chip-internals.md), [SID model architecture](issues/07-sid-model-architecture.md), [SID measurement data](issues/11-sid-measurement-data-sources.md).

- The digital part MUST be clocked every φ2 cycle during catch-up. A multi-cycle fast path MAY be added later as an optimisation. Digital state MUST be held in integers.
- **Oscillator:**
  - 24-bit accumulator; `osc_rst = test ∨ (sync ∧ source MSB rising)`.
  - Pulse lags the accumulator by 1 cycle, and test forces pulse to `$FFF`.
  - On the 6581 the saw MSB is unlatched, so combined waveforms write back into the accumulator MSB. On the 8580 it is latched.
- **Noise:**
  - 23-bit LFSR, taps 17/22, output bits 0, 2, 5, 9, 11, 14, 18, 20.
  - It shifts in two phases, starting 1 cycle after bit 19 rises.
  - Test holds phase 1, and the cells float to 1.
  - Combined waveforms pull LFSR bits low (writeback), which can lock the noise at zero.
- **Combined waveforms:** AND plus neighbour-bit pull-down, parameterised per SID model (fitted; see 3.10).
- **ADSR:**
  - 15-bit LFSR rate prescaler (periods 9…31251) whose stop value comes from a LUT. It is not reset on a rate change, which produces the ADSR delay bug (up to ~32768 cycles).
  - 5-bit LFSR exponential divider: 1/2/4/8/16/30 with breakpoints `$FF/$5D/$36/$1A/$0E/$06/$00`.
  - Sustain matches both nibbles.
  - The first cycle of attack or decay uses the wrong rate.
  - The counter freezes at `$00`, and a quick gate on/off at `$00` wraps it to `$FF`.
- **Read-back:**
  - OSC3 = upper 8 bits of voice 3's waveform selector output; ENV3 = voice 3's envelope counter.
  - POT does one conversion per 512 cycles and reads `$FF` when unconnected.
  - Open bus returns the last value written, which fades to 0.
- **Measured facts** (cited from VICE testprog READMEs):
  - Open-bus fade time: 8580R5 ~`$7A000`/~`$108000`, 6581 ~`$1D00`.
  - The 8580 has no write delay. The apparent lag comes from OSC3 being sampled at φ2-low while output is latched at φ2-high.
  - Noise settle and waveform-0 fade: `delaynoise`, `noiselfsrinit`, `osc3-wave0` (~3 s), `testwave00`.
  - 6581 DAC zero level: `zerolevel`.

### 3.10 SID analog part, fitted parameters, Chip presets and Fidelity

Sources: [SID model architecture](issues/07-sid-model-architecture.md), [Sourcing measurement-only SID parameters](issues/12-sourcing-measurement-only-parameters.md), [Fitting analog SID parameters](issues/17-fitting-analog-parameters.md), [Chip variation presets](issues/22-chip-variation-presets.md), [Performance budget](issues/18-performance-budget-and-headroom.md).

**Model structure**

- At `Fidelity::Full`, the waveform DACs, mixer, filter and volume MUST be evaluated every cycle (~1 MHz), before the ÷8 decimator.
- Analog state is `f64`; output is `f32`.
- There MUST be one `Sid` struct with a runtime SID-model enum that selects the table set, and a `match` in the filter step. No trait objects.
- Non-linear curves MUST be tables built once per chip (or shared per model and preset) at construction, using our own exp/tanh. They cover:
  - waveform and envelope DACs per model, from die R/2R ratios (6581 ≈ R/2.02R, non-monotonic, with +5 V leakage; 8580 ≈ R/1.98R, 4.759 V virtual ground);
  - combined waveforms;
  - the 6581 op-amp/VCR transfer and FC DAC.

  The per-cycle path is table lookups plus plain arithmetic.
- **6581 filter:** a die-structured state-variable filter. Its integrators are NMOS inverter op-amps plus a VCR, solved per cycle through tables. It distorts, and its resonance is weak.
- **8580 filter:** a near-linear state-variable filter with op-amp saturation. The cutoff comes from the 12-bit FC DAC scaled by the φ2 clock (about 4 % difference between PAL and NTSC). Resonance comes from the 8-switch network.
- **Board stage:** a separate per-chip stage in `sidra-sid`:
  - 10 kΩ/1 nF low-pass (≈16 kHz);
  - DC-blocking high-pass (≈16 Hz, fitted);
  - emitter follower;
  - 1 kΩ pull-down (6581 only).

  The board type follows the model by default (6581 → 250407/250425, 8580 → 250469) and MUST be overridable. Mixing happens after the board stages.
- EXT IN MUST be grounded.

**Parameter registry**

- The registry is Rust const data in `sidra-sid`, with one struct per model and board. There is no runtime parsing.
- Every value MUST carry a provenance tag (`die`, `measured`, `fact`, `fitted` or `placeholder`) plus its source.
- Provisional values are allowed in v1, but they MUST be visible.

**Fit pipeline** (`cargo xtask fit`)

- **Harness:** `scripts/fit-oracle/` is a C++ harness built into `.tools/`. It links libsidplayfp 2.16.1's reSIDfp through its public API only (write, read, clock, output) and records cycle-aligned output plus OSC3/ENV3 readback.
- **Stimuli:** **Fit stimuli** only, per SID model and per clock (PAL/NTSC):
  - DAC and envelope staircases, and `$D418` DC steps;
  - combined-waveform OSC3 scans (ST/PS/PT/PST/noise) at several frequencies;
  - filter sweeps: noise into LP/BP/HP, FC 0–2047 × resonance 0–15;
  - distortion sweeps.

  Tune audio MUST NOT be used.
- **Stages and losses:** the fit runs stage by stage, each stage freezing its parameters:
  1. DAC/DC transfer (sample L2);
  2. combined waveforms (OSC3 bit errors);
  3. filter cutoff and resonance (Welch log-PSD error);
  4. 6581 distortion and saturation (sample L2).
- **Optimiser:** argmin (Nelder–Mead/LM) with fixed seeds and the real `sidra-sid` in the loop. Oracle captures are cached in `.cache/` by content hash. No Python.
- **Output:** `sidra-sid/src/params/fitted.rs`, with exact f64 literals tagged `fitted` (source `fit:<group>`). The header records:
  - the oracle versions;
  - the harness and stimulus hashes;
  - the loss per group.

  A stage that misses its target is still written, but tagged `placeholder` and reported.
- **Reference settings:** fit against the pinned T2 6581 preset and reSIDfp's 8580 defaults.
- **When T2 fails:** fix the structure or the stimuli, never a fitted value.
- **`xtask fit --check`:** re-runs the fit within tolerance. It runs manually, not in `verify`.

**Chip presets**

- Each chip has two independent preset axes:
  - **filter:** `dark | default | bright`, fitted against reSIDfp `fcurve` (6581) or `frange` (8580) at about 0.2/0.5/0.8, and named after the cutoff measured after fitting;
  - **combined:** `weak | average | strong`, matching reSIDfp `-cww/-cwa/-cws`.
- The defaults are the pinned T2 settings: `fcurve=0.5`, `frange=0.5`, `-cwa`.
- Preset parameters are tagged `fitted` together with their oracle setting.
- A non-default preset with any stage still tagged `placeholder` MUST be hidden from the CLI and web.
- A live switch MUST rebuild the tables off the audio path and swap them in at a buffer boundary.
- Licensed measured datasets, if any arrive, become extra presets tagged `measured`. Their data goes in `data/measured/<dataset>/` with `LICENSE` and `SOURCE.md`. See [Requesting licences](issues/16-requesting-dataset-licences.md).

**Fidelity**

- `Fidelity::Full` is the default and the only setting T0–T2 verify.
- `Fidelity::Fast` evaluates the analog stage every 4th cycle. It MUST only be selected explicitly, never automatically.

**Required optimisations**

- Multi-SID chips are clocked in lock-step.
- Analog tables are shared per model and preset.
- Tables are built off the audio path.

An integer-index filter is noted as a possible later optimisation. See [Performance budget](issues/18-performance-budget-and-headroom.md).

### 3.11 Multi-SID mixing and output layout (`sidra-player`)

Source: [Multi-SID mixing and output channel layout](issues/19-multi-sid-mixing-and-output-layout.md).

- **Chip count:** 1–15 SIDs, clocked in lock-step. The performance budget is guaranteed for ≤3 chips only; beyond that it is best effort.
- **Output:** always interleaved stereo. A single SID is centred.
- **Panning:**
  - v5 hints MUST be honoured exactly as in the spec's tables (layout Standard / L/C/R / Center First / Fully Centered × mode Direct / Reverse / Group / Spread).
  - v3/v4 multi-SID tunes use Standard/Direct.
  - L = left only, R = right only, C = full level to both.
- **Gain:** each channel is divided by the number of chips feeding it. This is a fixed value known before playback, so the mix never clips. There is no limiter; there is a user volume control. One SID plays at the same level as the T2 reference.
- **Models:** per chip, taken from the header (§3.6) and overridable per chip. Each chip's board stage follows its own model.
- **Per-chip output:** each chip's mono output before panning (its Stem) MUST be exposed.

### 3.12 Song lengths

Source: [Songlength handling](issues/20-songlength-handling.md).

- **Precedence:**
  1. the `--duration` or API override;
  2. the embedded v5 table;
  3. `Songlengths.md5`;
  4. the default.
- **Finding the database:** search in this order. Never fetch it from the network.
  1. `--songlengths PATH`;
  2. `$SIDRA_SONGLENGTHS`;
  3. walking up from the tune's folder to find `DOCUMENTS/Songlengths.md5`.

  In the browser, the user uploads the database once and it is cached in IndexedDB.
- **MD5 format:** only the new format (HVSC #68 and later), the MD5 of the whole file including any v5 table. The old format and `.ssl` files are not supported.
- **Unknown length:** `render` uses 3:00 and warns; `play` runs until the user stops or skips. An entry of `00:00.000` means unknown.
- **Precision:** lengths are milliseconds, converted to an exact cycle count at the tune's clock. The output ends at that cycle, rounded to the nearest sample.
- **Fade:** none by default. `--fade <ms>` is opt-in and applied after the **Song length**.
- **Loop and advance:** at the end of a subtune, `play` moves to the next subtune and stops after the last one. `--loop` repeats the current subtune. `render` never loops.
- **Reporting:** `sidra info` and `window.sidra.state` MUST show each subtune's length and its source (override, embedded, database or default).

### 3.13 Player, resampler and native audio

Sources: [Rust audio stack and resampling](issues/04-rust-audio-and-resampling.md), as superseded by [Crate layout](issues/09-crate-layout-and-public-api.md); also [CLI UX details](issues/21-cli-ux-details.md).

- **Resampler:** two stages, both hand-rolled in `sidra-player`:
  1. a fixed FIR decimator from φ2 by M = 8 (about 70–90 taps);
  2. a polyphase sinc stage to the output rate.
- **Native real-time path:**
  - `cpal` (CoreAudio/ALSA/WASAPI) drives the output.
  - The emulation thread produces f32 frames into an `rtrb` SPSC ring (100–200 ms capacity, ~50 ms target fill).
  - The callback only copies and never blocks. On underrun it outputs silence or a fade and increments an atomic counter.
  - Control messages go via `crossbeam-channel`.
  - The audio device is the master clock, so there is no drift servo in v1.
- **Output rate:** the device's own rate; the player resamples to it.
- **Offline path:** single-threaded emulation → stage 1 → stage 2 → `hound`. 16-bit output gets TPDF dither.

### 3.14 CLI (`sidra-cli`)

Sources: [Crate layout](issues/09-crate-layout-and-public-api.md), [CLI UX details](issues/21-cli-ux-details.md), [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md), [Chip variation presets](issues/22-chip-variation-presets.md).

**Commands**

| Command | Purpose |
|---|---|
| `play` | real-time playback |
| `render` | WAV output |
| `info` | tune metadata (`--json` for a stable, versioned schema) |
| `dump` | T0 SID-write stream with a chip-index column; `--vice-compat` drops the column |
| `test` | testprog PRG with a cycle limit → `$D7FF` exit code (T1) |
| `devices` | list audio output devices |

**`render` flags**

| Flag | Meaning | Default |
|---|---|---|
| `TUNE` | input file | — |
| `-o FILE` | output file; `-` writes to stdout | — |
| `--out-dir DIR` | output directory | — |
| `-s N\|all` | subtune; `all` writes `<name>-NN.wav` | start song |
| `--duration` | length | — |
| `--fade` | fade-out | — |
| `--rate` | sample rate | 48000 |
| `--format s16\|s24\|f32` | sample format | `s16` |
| `--model [chip=]6581\|8580` | model per chip, repeatable | — |
| `--clock pal\|ntsc` | Video standard | — |
| `--fidelity full\|fast` | Fidelity | `full` |
| `--filter [chip=]dark\|default\|bright` | filter preset, repeatable | — |
| `--combined [chip=]weak\|average\|strong` | combined-waveform preset, repeatable | — |
| `--mono` | mix down to (L+R)/2 | — |
| `--stems` | one WAV per chip | — |
| `--songlengths` | database path | — |
| `--roms` | ROM directory | — |

`render` writes stereo WAV by default.

**`play` flags:** the same as `render` minus the output options, plus `--device NAME|INDEX` (default: the system device), `--loop` and `--quiet`.

**`play` keys** (only when attached to a terminal)

| Key | Action |
|---|---|
| `q` | quit |
| `space` | pause |
| `↓` / `↑` | next / previous subtune |
| `←` / `→` | seek ±10 s; seeking back restores the subtune's start snapshot and fast-forwards |
| `1` / `2` / `3` | mute a voice on the selected chip |
| `c` | cycle the selected chip |
| `f` | toggle Fidelity |
| `l` | toggle loop |
| `?` | help |

**Display**

- A header block shows title, author, release, format and version, each chip's model and address, the clock, the current subtune out of the total, and the length with its source.
- One live status line shows elapsed / length, Fidelity, speed as × real time, and which voices are muted.
- `--quiet` hides both.

**`info` contents:** header fields, MD5, load range, PSID driver location, SID addresses, models and panning, and per-subtune lengths with their sources.

**System ROMs**

- The ROM directory is `--roms`, then `$SIDRA_ROMS`, then the config file, then the default `./files/ROM`.

**Configuration**

- The config file is `$XDG_CONFIG_HOME/sidra/config.toml`, falling back to `~/.config/sidra/config.toml`.
- It holds only defaults for `roms`, `songlengths`, `device`, `fidelity`, `rate` and the preset keys.
- Precedence: flags, then environment, then config file, then built-in defaults.

**Exit codes**

| Code | General meaning | `sidra test` |
|---|---|---|
| 0 | success | pass |
| 1 | runtime error | fail |
| 2 | usage error | — |
| 3 | invalid input (tune, ROM or database) | — |
| 4 | — | cycle limit reached |

### 3.15 Web player (`sidra-web`)

Sources: [Browser player shape](issues/15-browser-player-shape.md), [Performance budget](issues/18-performance-budget-and-headroom.md), [Songlength handling](issues/20-songlength-handling.md), [Chip variation presets](issues/22-chip-variation-presets.md).

- **Worklet:** the `sidra-player` wasm module (`wasm32-unknown-unknown`) MUST be instantiated directly inside the AudioWorkletProcessor. Its bytes are sent over the port and instantiated asynchronously. It renders 128-frame quanta.
- **Worklet bindings:** plain C-ABI exports that render into a buffer in wasm memory. No wasm-bindgen glue in the worklet, which has no `TextDecoder`, `fetch` or `performance`.
- **Main thread:** a wasm-bindgen + TypeScript wrapper owns the public API and talks to the worklet over its port.
- **Scriptable API:** the page MUST expose `window.sidra` with:
  - `load(url | bytes, subtune)`;
  - `play()`, `pause()`, `stop()`;
  - `setSubtune(n)`;
  - `state()`, which includes per-subtune lengths and their sources;
  - `loadSonglengths(bytes)`;
  - `setChipPreset(chip, {...})`.

  The API MUST work with no GUI, from DevTools or Playwright. The GUI is one client of it.
- **Loading:** file picker, drag-and-drop, and `?sid=<url>` (CORS required). The user supplies the KERNAL, BASIC and character ROMs once; they are cached in IndexedDB.
- **Minimum page:** tune info, subtune selector, transport controls, preset dropdowns, and a headroom/underrun readout. The cost figure is shown only in debug builds.
- **Fidelity:** when underruns are measured, the page SHOULD suggest Fast with a one-click toggle. It MUST NOT switch on its own.
- **Browsers:** current Chrome, Firefox and Safari. Chrome is automated; Firefox and Safari are checked by hand before release.

---

## 4. Verification

### 4.1 Tiers

Sources: [Verification strategy](issues/08-verification-and-acceptance.md), [Reference oracles](issues/05-reference-oracles.md), [PSID driver timing contract](issues/14-psid-driver-timing-contract.md), [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md).

T0–T2 are mandatory gates. T3 is out of scope (§1.3).

- **T0 (register-write stream):**
  - The `(cycle, register, value)` SID-write stream for the first 60 s of every Subtune of every corpus Tune MUST match `vsid -sounddev dump`.
  - Equality means the same (register, value) sequence and exact cycle gaps within each play call. One constant cycle offset per subtune is allowed for when calls start.
  - Multi-SID tunes compare the merged stream, because VICE's dump has no chip id.
  - Recorded spec-vs-vsid exemptions apply.
- **T1 (digital SID state and timing suites):** 100 % pass of every exitcode test in Lorenz, VICE CPU, CIA, interrupts and SID testprogs, across old and new CIA and 6581 and 8580.
  - Pass/fail is read from `$D7FF` (`$00` pass, `$FF` fail), with per-test cycle limits and options from `testbench/c64-testlist.in`.
  - VIC screenshot, analyzer and interactive tests are excluded.
  - The 167 SID exitcode tests check OSC3/ENV3 against real-chip tables, so they are hardware ground truth.
- **T2 (audio against reSIDfp):** our render against the pinned reSIDfp render, gated per subtune against the reSID-vs-reSIDfp spread (§4.3).
  - Only one preset per model is gated: the 6581 pinned preset and the 8580 defaults. Chip variance is never gated.
  - Multi-SID tunes compare mono mixdowns.

### 4.2 Oracles and pinned versions

Sources: [Calibrating T2 audio tolerances](issues/13-calibrating-t2-audio-tolerances.md), [Recalibrating T2 tolerances on the files/ corpus](issues/24-recalibrating-t2-on-files-corpus.md), [T2 calibration README](../../scripts/t2-calibrate/README.md), [Reference oracles](issues/05-reference-oracles.md).

| Oracle | Version / source | Used for |
|---|---|---|
| VICE (brew) | 3.10 (reSID only) | T0 dumps (`-sounddev dump`), T1 reference behaviour |
| sidplayfp | 2.16.2, built from a SHA-256-pinned tarball into `.tools/sidplayfp-2.16.2/` | T2 renders |
| libsidplayfp | 2.16.1 (same build) | T2 renders, fit harness |
| VICE testprogs | SVN `svn.code.sf.net/p/vice-emu/code/testprogs`, pinned revision (rev 46460 at research time), fetched into a gitignored cache | T1 |
| Lorenz suite | 2.15 (public domain) | T1 |
| Python venv | numpy 2.3.5, scipy 1.16.3, `python@3.13` | T2 metrics |

- Brew `libsidplayfp` 3.x MUST NOT be used: it dropped reSID and moved reSIDfp out.
- The pinned T2 render command is:

  ```text
  sidplayfp --resid|--residfp -mof|-mnf -vpf --delay=0 --fcurve=0.5 --frange=0.5 -cwa -f48000 -p16 -m -os -t60 -fo0 -q -o<n> [-u<v>…]
  ```

  - `--delay=0` is mandatory.
  - The clock is forced to PAL, and the model is forced from the header.
  - Per-voice stems are made with `-u`.
- **VICE determinism:** VICE uses a random seed per run; `-seed 1` makes its output byte-identical. WAV recording works with `-sounddev wav -soundarg f.wav` and runs in real time.
- **reSIDfp determinism:** reSIDfp renders are not deterministic (reruns differ at about −55 dB). They also emit about 218 ppm more samples per emulated second than reSID and VICE. T2 MUST therefore compare with a drift warp, never by hash.
- **Assets:** testprogs and oracle renders are regenerated or fetched by script into gitignored `.cache/` and `.tools/`. Only metrics and hashes are committed, never WAVs.

### 4.3 T2 metrics and per-model gates

Sources: [Calibrating T2 audio tolerances](issues/13-calibrating-t2-audio-tolerances.md), with floors superseded by [Recalibrating T2 tolerances on the files/ corpus](issues/24-recalibrating-t2-on-files-corpus.md).

**Metric pipeline** (reference = reSIDfp)

1. Apply a 20 Hz DC block.
2. Compute the cross-correlation lag in non-silent 1 s windows (±250 ms).
3. Fit lag and drift with RANSAC, then warp the test signal onto the reference with a cubic spline. Short tunes use the corpus-median drift.
4. Apply a least-squares gain.
5. Compute:
   - SNR;
   - STFT log-spectral distance (2048/512 Hann, 80 dB floor);
   - per-voice 10 ms envelope error where the reference is above −50 dBFS (`env_act_*` counts only voices active for ≥ 0.5 s).
6. Flag subtunes as **degenerate** if the reference is silent (< −50 dBFS RMS) or audible for under 5 % (3 s) of the 60 s.

**Baselines** (committed, metrics only)

| File | Group | Subtunes |
|---|---|---|
| `spread-6581.csv` | single-SID 6581, PSID and RSID | 164 |
| `spread-8580.csv` | single-SID 8580, RoboCop 3 only | 20 |
| `spread-multisid.csv` | 2SID/3SID mono mixdowns | 24 |

**Per-subtune relative gates** (emulator vs reSIDfp, relative to that subtune's spread)

- SNR ≥ spread − 3 dB.
- LSD ≤ spread + 0.5 dB.
- Envelope mean ≤ spread + 1 dB.
- Envelope p95 ≤ spread + 2 dB.

**Corpus floors per model** (from ticket 24; these supersede ticket 13's absolute floors)

| Floor | 6581 | 8580 | Multi-SID |
|---|---|---|---|
| SNR (dB) | ≥ 1.5 | ≥ 1.5 | ≥ 1.5 |
| LSD (dB) | ≤ 5.4 | ≤ 3.6 | ≤ 5.0 |
| `env_act` mean (dB) | ≤ 5.0 | ≤ 4.0 | ≤ 6.4 |
| `env_act` p95 (dB) | ≤ 14.5 | ≤ 8.8 | ≤ 12.0 |

**Corpus medians:** SNR ≥ 10.7 dB and LSD ≤ 2.75 dB.

**Exclusions:** degenerate subtunes are excluded from the SNR and LSD gates.

**Self-regression** against reSIDfp: SNR ≥ 40 dB and LSD ≤ 0.6 dB (ticket 24, superseding ticket 13's 45 dB / 0.3 dB).

**8580 caveat:** the 8580 floors rest on one tune and MUST be revisited when more 8580 tunes arrive.

**v5 test file:** sidplayfp 2.16 can't render `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid`. Its T2 reference is its v4 original, which has identical song data. Its panning is checked by unit tests against the v5 spec tables.

### 4.4 Checks outside the gated default

- **`Fidelity::Fast`:** one sanity check against a looser T2 bound, and the same hash on native and WASM. See [Performance budget](issues/18-performance-budget-and-headroom.md).
- **Non-default presets:** the fit-loss targets are checked in `xtask fit --check`, plus a smoke render: no NaN, output within bounds, and the same hash on native and WASM. See [Chip variation presets](issues/22-chip-variation-presets.md).

### 4.5 Performance budget

Source: [Performance budget](issues/18-performance-budget-and-headroom.md).

| Target | 1 SID | 3 SIDs |
|---|---|---|
| Native, reference laptop | ≥ 20× real time | ≥ 10× real time |
| Browser AudioWorklet, slowest target (6× CPU-throttle proxy of the reference laptop) | ≥ 2× average, p99 < one 128-frame quantum | same |

- The budget is guaranteed for ≤ 3 SIDs only.
- **Spike baseline** (Apple M4 Max, `prototype/perf-budget`):
  - 1 SID: 26× native, 6–9× in the worklet, 3.2× on the throttle proxy;
  - 3 SIDs: 13× native, 6× in the worklet, 1.5× on the throttle proxy;
  - 3 SIDs at Fast: 3.6× on the throttle proxy.
- The analog stage is about 72 % of the per-cycle cost.

### 4.6 Corpus

Sources: the [map](map.md), [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md), [Recalibrating T2 tolerances](issues/24-recalibrating-t2-on-files-corpus.md), [v5 README](../../files/v5/README.md).

- Every `files/**/*.sid` is the T0–T2 verification corpus. It has 24 tunes:
  - single-SID PSIDs in `files/`;
  - RSIDs Myth, Arkanoid, RoboCop and Analoque (2SID at `$D500`);
  - 2SID Phonky and Super Mario Bros 64;
  - 3SID Acid Storm and Devil's ReSIDence;
  - the 8580 tune RoboCop 3;
  - our derived v5 file `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid` (L/C/R, Direct, 3 SIDs at `$D400/$D420/$D440`).
- System ROMs are in `files/ROM/`.
- For T2, tunes with more than 20 subtunes use a deterministic, evenly spaced sample that includes the start song.
- Supremacy (clock "unknown") renders as PAL.

### 4.7 Verification entry point

Sources: [Crate layout](issues/09-crate-layout-and-public-api.md), [Verification strategy](issues/08-verification-and-acceptance.md), [Browser player shape](issues/15-browser-player-shape.md).

- `cargo xtask verify` MUST:
  - fetch the cached testprogs;
  - check the pinned oracle tools;
  - run T0–T2;
  - run the headless Chrome smoke test through `window.sidra`.
- `xtask fit --check` is manual and not part of `verify`.
- The CI provider is chosen once the repo has a remote.

---

## 5. Milestones

Source: [Spec-to-tickets slicing](issues/23-spec-to-tickets-slicing.md).

| # | Scope | Closing gate |
|---|---|---|
| M0 | workspace, `xtask`, oracle tooling, `verify` skeleton | — (none stated) |
| M1 | 6510 CPU including illegal opcodes (§3.1) | T1 Lorenz and VICE CPU tests |
| M2 | bus, PLA, CIAs, VIC timing without video, cold boot to `READY.` (§3.2–3.5) | T1 CIA and interrupt tests, plus boot reaches `READY.` |
| M3 | PSID driver and `sidra dump` (§3.6–3.7) | T0 on all single-SID PSIDs |
| M4 | SID digital part: oscillators, envelopes, OSC3/ENV3 (§3.9) | T1 SID testprogs (6581) |
| M5 | 6581 analog part (DAC, filter, distortion) and fit pipeline; `render` produces WAVs (§3.10) | T2 6581 baseline and `fit --check` |
| M6 | player, resampler, CLI `play`/`render`/`info`, song lengths (§3.12–3.14) | CLI acceptance tests and native performance ≥ 20× (1 SID) |
| M7 | RSID, 8580 and Chip presets (§3.8, §3.10) | T0 and T2 for RSID and 8580, plus T1 SID tests (8580) |
| M8 | multi-SID: panning, stems, v5 (§3.11) | T0 and T2 multi-SID, plus performance ≥ 10× with 3 SIDs |
| M9 | WASM, AudioWorklet, `window.sidra` (§3.15) | bit-identical hashes across native and WASM, plus the worklet budget |

**Ordering**

- M0 → M5 MUST run strictly in sequence.
- Then M6, M7 and M8 MAY run in parallel.
- M9 depends only on M6.

**Process**

- Each milestone splits into backlog issues in `.scratch/sidra-impl/issues/`, each sized for one agent session.
- Issues are labelled `ready-for-agent` or `needs-human` and built with the `tdd` skill.
- A milestone issue is closed by its gate.
- Once the user has reviewed this spec, the map is closed with a final Decisions line pointing to the spec, and then the backlog is generated.

---

## 6. Open risks and known gaps

- **Analog accuracy is relative only.** It is fitted to reSIDfp, so the 6581 distortion, the 8580 filter, output polarity, the ~16 Hz high-pass and the combined waveforms (N+P never sampled) have no hardware ground truth. See [SID measurement data](issues/11-sid-measurement-data-sources.md) and [Sourcing measurement-only SID parameters](issues/12-sourcing-measurement-only-parameters.md).
- **Dataset licence requests are held.** Four drafts ([assets](assets/16-licence-requests.md)) are unsent by the user's choice. If a licence is granted, measured presets can be added (see the [map](map.md), "Not yet specified").
- **The 8580 baseline rests on one tune** (RoboCop 3, 9 non-degenerate subtunes). See [Recalibrating T2 tolerances](issues/24-recalibrating-t2-on-files-corpus.md).
- **No genuine HVSC v5 tune exists yet.** The v5 case uses our derived file until one does. See the [v5 README](../../files/v5/README.md).
- **Phone performance is tight.** 3 SIDs at Full measured only 1.5× on the throttled proxy, below the ≥ 2× worklet budget, which makes Fast the expected mitigation. The throttle doesn't reach the worklet thread, so the proxy is the throttled main thread. See [Performance budget](issues/18-performance-budget-and-headroom.md).
- **Local toolchain:** this machine's rustup `stable` toolchain was broken during the spikes. See [Browser player shape](issues/15-browser-player-shape.md).

---

## 7. Spec review notes

These are contradictions and gaps found in the sources. They are recorded here and deliberately not resolved.

1. **Snapshots vs "no snapshots".** [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md) says every tune starts from a real KERNAL cold boot, "no snapshots". [PSID driver timing contract](issues/14-psid-driver-timing-contract.md) (item 8) and [CLI UX details](issues/21-cli-ux-details.md) (seek back) restore a post-boot snapshot. Ticket 14 requires bit-identity with a real boot, but neither ticket says it supersedes ticket 06.
2. **VICE WAV recording flags.** [Reference oracles](issues/05-reference-oracles.md), and its map line, say to use `-soundrecdev wav` and that `-sounddev wav` is wrong. [Calibrating T2](issues/13-calibrating-t2-audio-tolerances.md) found the opposite: `-soundrecdev wav` writes only a header and `-sounddev wav -soundarg` works. Ticket 13 is later, but the map line wasn't updated.
3. **sidplayfp build.** [Verification strategy](issues/08-verification-and-acceptance.md) says to build the sidplayfp CLI "against brew `libsidplayfp`". Ticket 13 found brew 3.x unusable and builds libsidplayfp 2.16.1 from source. Ticket 08 wasn't amended.
4. **Corpus location in ticket 08.** [Verification strategy](issues/08-verification-and-acceptance.md) defines T0 over "every Tune in `roms/`". The map note (2026-12-02) moved the corpus to `files/`. Ticket 08 has no amendment.
5. **Map lines for tickets 04 and 13 are stale.** The 04 line still names rubato (dropped by ticket 09). The 13 line gives a single "envelope ≤ spread+1 dB" gate, while ticket 13 has separate mean (+1 dB) and p95 (+2 dB) gates.
6. **Relative envelope gates and `env_act`.** Ticket 24 switches the envelope *floors* to `env_act_*` because the issue-13 metric fails on idle-voice transients. It doesn't say whether the *per-subtune relative* envelope gates also use `env_act_*`, or whether degenerate subtunes are excluded from the envelope gates. It only says they are excluded from the SNR and LSD gates.
7. **Pan override in the API.** [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md) (item 3) allows a user override `header | mono | custom list`. [CLI UX details](issues/21-cli-ux-details.md) (item 9) says there is no pan override in v1, only `--mono`. It's unclear whether the library API keeps `custom list`.
8. **Pinning a genuine v5 tune.** The first amendment to ticket 19 says one HVSC v5 tune "is still to be pinned (URL + SHA-256)". The second amendment uses our derived file, to be replaced "once one exists". It's unclear whether the pin is still a v1 task.
9. **T0 for the v5 file.** Ticket 24 says "T0/T2 for the v5 file compare its mono mixdown against the v4 renders". T0 is a register-write stream, not a mixdown. There is no T0 reference rule for v5, and VICE 3.10's support for v5 isn't recorded.
10. **M5 needs later work.** The M5 gate is the T2 6581 baseline, but `spread-6581.csv` includes RSID subtunes (Myth, Arkanoid, RoboCop), and RSID support is M7. M5 "produces WAVs", but the resampler is M6. No gate subset for M5 is defined.
11. **M0 has no gate.** [Spec-to-tickets slicing](issues/23-spec-to-tickets-slicing.md) lists a gate for M1–M9 only.
12. **Testprogs that need D64.** [Reference oracles](issues/05-reference-oracles.md) notes that a few testprogs need D64 mounting. T1 requires 100 % of exitcode tests, but disk emulation beyond RSID boot is out of scope. There is no recorded exclusion or mechanism.
13. **Default chip revisions.** CIA (6526 vs 6526A) and NTSC VIC (6567R8 vs R56A) are runtime enums, but no default for playback is recorded. Ticket 02 listed "CIA/VIC revision per tune (STIL?)" as open.
14. **Open items from [Host machine timing](issues/02-host-machine-timing.md) never closed.** The crystal divisors, the CIA pipeline details (period = latch+1, load latency), the ANE/LXA constant choice and the `$01` write latency aren't decided anywhere. "Defaults mirror VICE x64sc" covers only the power-on state.
15. **Open items from [Rust audio stack](issues/04-rust-audio-and-resampling.md) never closed.** These are the resampler quality target (96 vs 120 dB stopband), the confirmation of M = 8 vs 4 by benchmark (ticket 09 states ÷8), and whether a macOS ≥ 14.2 minimum is acceptable.
16. **TPDF dither vs determinism.** Ticket 04 requires TPDF dither for 16-bit WAV, and `s16` is the default format. The dither's randomness source and seed aren't specified with respect to ADR 0002 and hash-based checks.
17. **BASIC-flag RSID mechanics.** [SID file player environment](issues/03-sid-file-player-environment.md) listed "BASIC RUN mechanics" as open. No later ticket specifies how `RUN` is injected.
18. **Fast-mode T2 bound.** [Performance budget](issues/18-performance-budget-and-headroom.md) requires "one sanity check against a looser T2 bound" for Fast but gives no number.
19. **Fit stage targets.** [Fitting analog SID parameters](issues/17-fitting-analog-parameters.md) says each stage's target is "set in the stimulus spec, derived from the T2 spread". No stimulus spec or numeric targets exist yet.
20. **"Reference laptop" isn't named.** The native budget is relative to a "reference laptop" (the spike ran on an Apple M4 Max). How M9's "slowest target" is measured inside the worklet is open, given that CDP throttling doesn't reach the worklet thread.
21. **T0 exemption list.** Ticket 14 requires recording spec-vs-vsid T0 exemptions per tune, but no location or format is given.
22. **T0 subtune coverage.** T0 covers "every Subtune", while T2 samples at most 20 subtunes per tune. It's unclear whether T0 also uses the sample for tunes such as Super Mario Bros 64 (37 subtunes).
23. **v5 spec copy not yet in `docs/`.** Ticket 14 requires a copy of HVSC v5 in `docs/` and `docs/SID_file_format.txt` marked superseded. The repo still has only the old file. This is a pending action rather than a contradiction.
24. **Ticket 17's open item is superseded.** Ticket 17 left "chip-variation presets remain open items". [Chip variation presets](issues/22-chip-variation-presets.md) later resolved them, but ticket 17 wasn't amended.

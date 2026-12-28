# sidra: hand-off specification

Status: reviewed draft (2026-12-02); decisions from [Spec review gaps](issues/25-spec-review-gaps.md) folded in
Source: the [map](map.md) and its resolved tickets in [`issues/`](issues/), the [glossary](../../GLOSSARY.md), the ADRs in [`docs/adr/`](../../docs/adr/), and the project rules in [`CONSTITUTION.md`](../../CONSTITUTION.md) and [`AGENTS.md`](../../AGENTS.md).

`sidra` is a Rust library, native CLI and browser WASM player that emulates a cycle-exact C64 **Host machine** and a reSID-class **SID** (6581 and 8580) well enough to play every **PSID** and **RSID** **SID file** in `files/` and in HVSC at large.

How to read this document:

- The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are normative.
- Each requirement links the ticket that decided it. The ticket's `## Answer` (with its amendments) is the authority. Where a later ticket supersedes an earlier one, this spec follows the later ticket and says so.
- Domain terms are those of the [glossary](../../GLOSSARY.md). They are bold on first use.
- This spec makes no new decisions. The draft's review notes were resolved in [Spec review gaps](issues/25-spec-review-gaps.md), the follow-ups in [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md), and both are folded into the sections below. Contradictions found since are listed in [Review notes](#7-review-notes), not resolved.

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

v1 makes no claims of matching real chips. Digital and timing accuracy is worded "per VICE testprogs" or "vs VICE" (T0 and T1). Analog accuracy is worded "vs reSIDfp", within T2 tolerance only. See [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md), [Sourcing measurement-only SID parameters under the clean-room rule](issues/12-sourcing-measurement-only-parameters.md) and Constitution U9.

### 1.3 Non-goals and out of scope

These are out of scope; each links the ticket that ruled it out (see the [map](map.md)).

- Video output, or rendering the VIC-II picture. Only VIC-II bus timing and interrupts are emulated.
- Compute's Sidplayer MUS files.
- A native desktop GUI player. The browser player is in scope.
- Disk drive, tape and cartridge emulation beyond what RSID boot needs.
- T3 real-hardware recording comparison: there is no hardware and no license-clear recordings exist. See [Sourcing measurement-only SID parameters](issues/12-sourcing-measurement-only-parameters.md).
- PlaySID extended digi registers (`$D41D` and up) for psidSpecific tunes. See [PSID driver timing contract](issues/14-psid-driver-timing-contract.md).
- A Worker + SharedArrayBuffer browser fallback. See [Performance budget](issues/18-performance-budget-and-headroom.md).
- FM OPL (SFX Sound Expander) tunes, HVSC v5 flag bit 11. These tunes MUST be rejected with a clear error. See [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md).
- A WASI CLI target. See [Implementation language](issues/10-implementation-language-for-wasm.md).
- An 8580 digiboost option, and EXT IN input (it is grounded). See [SID model architecture](issues/07-sid-model-architecture.md).
- Manual or custom panning in v1, in the CLI and in the library API; the file's own panning or mono are the only choices. See [CLI UX details](issues/21-cli-ux-details.md) and [Spec review gaps](issues/25-spec-review-gaps.md).
- A genuine HVSC v5 tune is not a v1 requirement; swapping one in for the derived test file is a backlog item, not a gate. See [Spec review gaps](issues/25-spec-review-gaps.md).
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

- The core crates (cpu, sid, sidfile, machine, player) MUST NOT have platform dependencies; platform code lives in the `sidra-cli` and `sidra-web` adapters (Constitution C2).
- The license MUST be `MIT OR Apache-2.0`, and every dependency MUST have a compatible license (Constitution L3, E3).
- The toolchain is Rust edition 2024, stable only, pinned via `rust-toolchain.toml`; targets are native and `wasm32-unknown-unknown`. See [`AGENTS.md`](../../AGENTS.md).
- **System ROMs** MUST be supplied by the caller as bytes. They and third-party tunes MUST NOT be embedded or redistributed in any artifact (Constitution L2).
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
- a song-length override;
- panning: the file's own panning or mono only (no custom list). See [Spec review gaps](issues/25-spec-review-gaps.md).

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
- 16-bit TPDF dither MUST use a seeded deterministic PRNG, so dithered output stays bit-identical; hash checks fix the seed. See [Spec review gaps](issues/25-spec-review-gaps.md).
- Constitution C1 and D10 restate this rule as project policy.

### 2.5 Clean-room rule (ADR 0001)

Sources: [ADR 0001](../../docs/adr/0001-clean-room-sid-implementation.md), Constitution L1, [Sourcing measurement-only SID parameters](issues/12-sourcing-measurement-only-parameters.md), [Fitting analog SID parameters](issues/17-fitting-analog-parameters.md).

- The SID and C64 core MUST be implemented clean-room from hardware documentation and published research. Contributors MUST NOT read reSID(fp) or VICE source while writing equivalent modules. Constitution L1 widens this: the source of reSID, reSIDfp, VICE, libsidplayfp and other SID emulators MUST NOT be read, copied or translated, even to debug a mismatch; oracles are used only as binaries or through their documented CLI or public API.
- reSIDfp and VICE are **Reference oracles** only: we use their rendered output, register readback and test programs.
- Hardware figures quoted in READMEs, tickets or docs of GPL projects MAY be used, with a citation. Their files, tables and code MUST NOT be copied or vendored.
- Numeric analog parameters MAY be fitted black-box against oracle output. The model's *structure* MUST be justified by die or schematic evidence.
- A harness that links an oracle library only through its public API counts as black-box use. It lives in `scripts/` and is never part of sidra.
- VICE's PSID driver bytes MUST NOT be copied. See [PSID driver timing contract](issues/14-psid-driver-timing-contract.md).
- Off-limits prior art includes zinc64 and resid-rs, which are GPL. See [Implementation language](issues/10-implementation-language-for-wasm.md).

### 2.6 Project rules (Constitution and AGENTS.md)

Sources: [`CONSTITUTION.md`](../../CONSTITUTION.md) (version 1.0.1), [`AGENTS.md`](../../AGENTS.md).

The Constitution outranks `AGENTS.md`, which outranks this spec and the ADRs. Its test rules use the prefix U (U1–U11), so they don't clash with the verification tiers T0–T3. The rules that shape this spec:

- **Tests:**
  - U1: every feature or fix is built test-first, red then green (the `tdd` skill).
  - U3: the `no_std` core crates MUST reach 100 % line and region coverage with `cargo llvm-cov` on stable.
  - U9: every accuracy claim MUST name its evidence (tier, oracle, pinned version). Without a real-chip evidence record, a claim reads "vs <oracle>" (see §1.2).
  - U10: parsers and serializers (SID file, Songlengths, WAV, dump, config, `info --json`) MUST have malformed, truncated, boundary, oversized and incompatible-version tests.
  - U11: performance-critical paths MUST have retained benchmarks with environment metadata.
- **Untrusted input (S2):** SID files, Songlengths databases, ROMs, config and browser input MUST be validated at the boundary. Emulated 6510 code is untrusted too: every opcode sequence and memory access MUST have defined behavior and MUST NOT panic the host.
- **External formats (C10):** each consumed format MUST have a pinned normative copy in `docs/` with its source URL. The Songlengths.md5 and VICE dump copies are M0 backlog items (§5). Divergence from the copy is a defect, and deliberate oracle divergence needs a recorded exemption (§4.1).
- **Emitted formats (C6):** `info --json`, the dump format and config MUST carry an explicit versioned schema.
- **Config consistency (C3):** config concepts, defaults and validation MUST be the same across CLI, config file, API and `window.sidra`.
- **Performance (P1–P7):** budgets MUST be automated or reproducible measurements, and a regression of more than 10 % against the committed baseline blocks merge. The real-time audio path (the cpal callback and the AudioWorklet `process`) MUST NOT allocate, lock, block, do I/O or build tables.
- **Generated files (E6):** `fitted.rs` is regenerated only by `cargo xtask fit` and MUST NOT be hand-edited.
- **Cancellation (Q11):** render, fit and verify MUST be cancellable.
- **Git (G1, G6):** until the repo has a remote, planning-only changes MAY go directly to `main`, and code MUST go on a feature branch. Commits use Conventional Commits with the Copilot trailer.

---

## 3. Per-subsystem requirements

### 3.1 6510 CPU (`sidra-cpu`)

Sources: [Host machine timing](issues/02-host-machine-timing.md), [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).

- The CPU MUST be a per-cycle state machine in which each step performs exactly one bus access. This covers dummy reads, RMW double-writes, and RDY being ignored on writes, following the per-cycle tables in `docs/64doc.txt`. Note that `65xx_ins.txt` is a CRLF duplicate of `64doc.txt`.
- It MUST implement all illegal opcodes. ANE/LXA (magic constant) and SHA/SHX/SHY/TAS (`&(H+1)` drop-off) MUST react to VIC DMA (RDY) timing.
- The ANE/LXA constant is whatever passes the T1 testprogs; the choice MUST be cited in code. See [Spec review gaps](issues/25-spec-review-gaps.md). The ANE constant differs between real chips, and the T1 suites were recorded on different ones: the default follows VICE (`$EF`, `$EE` in a RDY stall), and the CPU can be built with another constant (Lorenz's suite runs with `$EE`).
- Interrupt timing MUST:
  - poll at the end of the penultimate cycle;
  - delay by one instruction after CLI/SEI/PLP, but not after RTI;
  - delay IRQ/NMI by one instruction after a taken branch that doesn't cross a page;
  - choose the vector after cycle 4, so that BRK hijacking works;
  - use 7-cycle interrupt sequences.

  Sources: nesdev (Visual6502-derived) and VTP `interrupts/branchquirk`.
- IRQ recognition during DMA MUST match the real-hardware `irqdma` dumps.
- **Writes and interrupts under BA:** RDY MUST be ignored on every write cycle, including stack pushes (PHA, PHP, JSR, the interrupt sequence) and both RMW writes, so writes on the first BA-low cycles complete and only the next read stalls. An IRQ arriving while an instruction's last cycle is stalled MUST be taken as the `irqdma` dumps show. `x64sc` agrees; `vsid` (VICE 3.10) doesn't: its interrupt-sequence pushes save no stall cycles, its `JSR` pushes and RMW writes act about one cycle early, and it ignores an IRQ that arrives in a stalled last cycle. Where a badline meets such code, `vsid`'s play calls land 1–3 cycles away from sidra's, and those subtunes are T0 exemptions (§4.1). See [Close the T0 residuals](../sidra-impl/issues/85-m3-t0-residuals.md).
- The CPU alone is verified by the Dormann and nestest suites on a bare bus (M1). Lorenz needs a booted machine and gates M2 (§4.1). See [Bundled CPU test suites](issues/27-bundled-cpu-test-suites.md).

### 3.2 Bus, PLA and `$01` port (`sidra-machine`)

Sources: [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md), [Host machine timing](issues/02-host-machine-timing.md).

- There MUST be one concrete C64 bus with static dispatch.
- PLA banking MUST be driven from `$01`, with EXROM/GAME fixed high (no cartridges).
- I/O in `$D000–$DFFF` MUST be dispatched by page.
- A SID mapping table MUST cover the `$D400–$D7FF` mirrors and the multi-SID addresses: `$Dxx0`, from v3/v4/v5 headers, including `$D500` and `$DE00`–`$DFE0`. See [SID file player environment](issues/03-sid-file-player-environment.md).
- A test-only `$D7FF` exit-code register MUST be available, enabled by config. See [Reference oracles](issues/05-reference-oracles.md).
- `$01` MUST power on with DDR = DATA = 0, which the pull-ups read as `$17`. Unused bits 6–7 MUST fade over time; Boot_Zak_v2.sid depends on this.
- The `$01` write latency is whatever passes the T1 testprogs, cited in code. See [Spec review gaps](issues/25-spec-review-gaps.md).

### 3.3 CIA 6526/6526A

Source: [Host machine timing](issues/02-host-machine-timing.md).

- The CIA model MUST be selectable per chip as a runtime enum: 6526 or 6526A/8521. See [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).
- **Default:** the CIA follows the effective model of SID #1 (`$D400`): 6526 with a 6581, 6526A with an 8580. This holds for multi-SID tunes and per-chip `--model` overrides too. The `--cia` override MUST still apply. There is no per-tune STIL lookup. See [Spec review gaps](issues/25-spec-review-gaps.md) and [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md).
- The old 6526 MUST raise IRQ one cycle later than the 6526A.
- Pipeline details (period = latch+1, load latency) are whatever passes the T1 testprogs, cited in code. See [Spec review gaps](issues/25-spec-review-gaps.md).
- ICR-read/timer-B races and NMI-ack timing MUST follow the per-model real-machine evidence in VICE `CIA/*` and `interrupts/cia-int`.
- Latch writes MUST behave exactly. Wizball's play routine rewrites the CIA1 TA latch 4× per frame. See [SID file player environment](issues/03-sid-file-player-environment.md).

### 3.4 VIC-II timing (headless)

Sources: [Host machine timing](issues/02-host-machine-timing.md), [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md).

- Supported VIC-II revisions MUST be 6569 (PAL), 6567R8 and 6567R56A (NTSC), selected by a runtime enum.
- **Default:** 6569 for PAL, 6567R8 for NTSC; overridable, with no per-tune STIL lookup. See [Spec review gaps](issues/25-spec-review-gaps.md).
- **Crystal clocks** are fixed: PAL 17.734475 MHz ÷ 18, NTSC 14.31818 MHz ÷ 14. See [Spec review gaps](issues/25-spec-review-gaps.md).

  | Video standard | Clock | Lines × cycles | Cycles per frame |
  |---|---|---|---|
  | PAL 6569 | 985.248 kHz (17.734475 MHz ÷ 18) | 312 × 63 | 19 656 |
  | NTSC 6567R8 | 1022.7 kHz (14.31818 MHz ÷ 14) | 263 × 65 | 17 095 |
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

Sources: [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md), [SID file player environment](issues/03-sid-file-player-environment.md), [PSID driver timing contract](issues/14-psid-driver-timing-contract.md), [Spec review gaps](issues/25-spec-review-gaps.md).

- The **Power-on state** defaults MUST mirror VICE x64sc, as documented: RAM init pattern, `$01` bit 6–7 fade timing, and CIA/VIC reset state. They MUST be overridable parameters.
- RAM MUST be randomized only when an explicit seed is given.
- Every Tune, PSID or RSID, MUST get one real KERNAL rev 3 cold boot to the BASIC idle loop (`READY.`) when it loads. Only then is the tune loaded and handed to the PSID driver or the RSID entry point. The PSID driver then resets RAM as `vsid` leaves it (§3.7, RAM).
- KERNAL rev 1 MUST NOT be the default: it differs (TA `$411B`, no PAL/NTSC detection).
- A **Subtune** change or a seek back MUST restore the snapshot taken after that tune's boot. This overrides "no snapshots" in [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md). A test MUST check that the restore is bit-identical to a fresh cold boot. See [PSID driver timing contract](issues/14-psid-driver-timing-contract.md) and [Spec review gaps](issues/25-spec-review-gaps.md).

### 3.6 SID file parsing (`sidra-sidfile`), including v5

Sources: [SID file player environment](issues/03-sid-file-player-environment.md), [PSID driver timing contract](issues/14-psid-driver-timing-contract.md), [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md), [Songlength handling](issues/20-songlength-handling.md).

- The normative format is HVSC SID file format v5 (2026-10-09), pinned with its source URL in [`docs/SID_file_format_v5.txt`](../../docs/SID_file_format_v5.txt) (Constitution C10). `docs/SID_file_format.txt` is marked superseded. The old file has errata: the speed-wrap off-by-one, cross-standard CIA substitution for VBI tunes, and swapped NTSC 17045/17095 numbers.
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
- **RAM:** after the cold boot and before the image is loaded, RAM MUST be set as `vsid` (VICE 3.10) leaves it for init, measured black-box (ADR 0001, [T0 residuals](issues/85-m3-t0-residuals.md)): `$00` below `$0800`, then `$FF` in the low half (`$xx00–$xx7F`) of every page and `$00` in the high half. Only `$0000/1` and the KERNAL's `$0314–$0319` vectors keep their boot values. Tunes that read uninitialised RAM (Platoon) depend on it. This amends §3.5 for PSIDs only.
- **IRQ handler**, in this order (HVSC v5, except that `vsid` acknowledges after play, not before):
  1. save A, X and Y (the RAM `$FFFE` entry does what the KERNAL's `$FF48` does, including its `TSX`, so play sees X = `$F9` from the idle stack);
  2. save `$01`;
  3. set `$01` for the play address, and call play with A = that `$01` value;
  4. `JSR play`;
  5. restore `$01`, then acknowledge the IRQ source: an interrupt that came due while play ran is dropped, and one a play that clears I lets in re-enters the handler at once;
  6. restore the registers, and `RTI`.
- **Timing**, which is what `vsid` (VICE 3.10) takes, measured black-box (ADR 0001):
  - From the RAM IRQ entry to `JSR play`: 46 cycles. After play returns, the acknowledgement ends at cycle 14 (VBI) or 15 (CIA), and the `RTI` at cycle 40; that sets the idle loop's phase against the next interrupt.
  - Through `$0314` from the KERNAL's `$FF48` (an IRQ taken with the KERNAL in, during init or play): 7 cycles more to `JSR play`, and 1 fewer from play's return to the end of the `RTI`.
  - The driver's code MUST fit its page; setup that nothing times (CIA1 timer B, CIA2's timers, the PAL flag) is done before it runs.
- **`$01` rule:** before every call (init and play separately) set `$01` from the called address:

  | Called address | `$01` |
  |---|---|
  | `< $A000` | `$37` |
  | `< $D000` | `$36` |
  | `$D000–$DFFF` | `$34` |
  | `≥ $E000` | `$35` |

  See [SID file player environment](issues/03-sid-file-player-environment.md).
- **Init:**
  - Call it with SEI, A = song−1, X = Y = 0, and SP = `$FF`.
  - Set `$01` from the init address.
  - There is no timeout.
  - Arm the play interrupt before init (HVSC v5): its source is enabled and acknowledged just before `JSR init`. An interrupt that comes due during init is served right after init returns, and an init that clears I gets play calls while it runs.
  - **Frame position:** init's first opcode fetch is where `vsid`'s is: PAL line 9, cycle 1; NTSC line 8, cycle 46, plus a lag of `10k + 3⌊k/8⌋ + 4·[CIA speed] + [song > 32]` cycles, with k = min(song, 32) − 1, minus the banking cost of init's memory configuration (`$37` 0, `$36` 1, `$34` 6, `$35` 12 cycles). If play ≠ 0, also subtract play's banking cost, plus 1 more if init's configuration is `$37` and play's isn't. If play = 0, drop the lag and start 60 cycles earlier. The costs are the same on PAL and NTSC. In CIA mode, timer A starts 44 cycles before the acknowledge, so its phase against init is `vsid`'s.
  - `vsid` writes `$D418` = `$0F` before init. The driver doesn't, and T0 skips that write.
  - After init returns, if play ≠ 0, set `$01` = `$35` and idle in a `JMP` loop with I clear. If play = 0, clear I and leave `$01` as init left it.
  - Output from init itself (such as digis) MUST still be rendered.
  - Log a diagnostic if init is still running after 1 s of emulated time.
  - If play = 0, leave the tune's own IRQ setup alone.
- **Triggers:**
  - **VBI:** a VIC raster IRQ on line 0. CIA1 TA keeps running with its IRQ masked. See [SID file player environment](issues/03-sid-file-player-environment.md).
  - **CIA:** CIA1 timer A in continuous mode, latch `$4025` (PAL) or `$4295` (NTSC), acknowledged by reading `$DC0D`.
  - Stop the other timers with their latches at `$FFFF`. Set `$02A6` from the clock flag. See [SID file player environment](issues/03-sid-file-player-environment.md).
- **psidSpecific:** implement its speed and clock semantics. The extended digi registers are out of scope.
- **Spec vs VICE:** where VICE vsid differs from the HVSC spec, the spec wins, and each affected tune MUST be recorded as a T0 exemption in `verification/t0-exemptions.toml` (§4.1).

### 3.8 RSID start-up

Sources: [SID file player environment](issues/03-sid-file-player-environment.md), [Emulation scheduling architecture](issues/06-emulation-scheduling-architecture.md), [Spec review gaps](issues/25-spec-review-gaps.md).

- The start state MUST be exactly the cold-reset state of KERNAL rev 3:
  - raster `$137` with its IRQ not enabled (`$D011=$9B`, `$D012=$37`);
  - CIA1 TA at 60 Hz with its IRQ on;
  - `$01=$37` and `$0314=$EA31`;
  - `$02A6` from VIC detection.
- Boot the real KERNAL, then load the image. Start with a `SYS`-style entry: `$030C` = song−1, `$01=$37`.
- **BASIC-flag tunes:** after the cold boot reaches `READY.`:
  1. load the payload;
  2. set the BASIC program-end pointers to the end of the load;
  3. write song−1 to `$030C`, as the v5 spec requires;
  4. type `RUN` plus Return into the keyboard buffer (`$0277`, count at `$C6`).

  See [Spec review gaps](issues/25-spec-review-gaps.md).
- The corpus exercises these cases:
  - RoboCop songs 1–5 install a raster IRQ via `$0314` that exits through KERNAL `$EA7E`;
  - RoboCop songs 6–7 play `$D418` samples from a busy loop inside init, while the KERNAL IRQ keeps running;
  - Analoque has its second SID at `$D500`.

### 3.9 SID digital part (`sidra-sid`)

Sources: [SID chip internals](issues/01-sid-chip-internals.md), [SID model architecture](issues/07-sid-model-architecture.md), [SID measurement data](issues/11-sid-measurement-data-sources.md).

- The digital part MUST be clocked every φ2 cycle during catch-up. A multi-cycle fast path MAY be added later as an optimization. Digital state MUST be held in integers.
- **Oscillator:**
  - 24-bit accumulator; `osc_rst = test ∨ (sync ∧ source MSB rising)`.
  - Pulse lags the accumulator by 1 cycle, and test forces pulse to `$FFF`.
  - On the 6581 the saw MSB is unlatched, so combined waveforms write back into the accumulator MSB. On the 8580 it is latched.
- **Noise:**
  - 23-bit LFSR, taps 17/22, output bits 0, 2, 5, 9, 11, 14, 18, 20.
  - It shifts in two phases, starting 1 cycle after bit 19 rises.
  - Test holds phase 1, and the cells float to 1.
  - Combined waveforms pull LFSR bits low (writeback), which can lock the noise at zero.
- **Combined waveforms:** AND plus neighbor-bit pull-down, parameterized per SID model (fitted; see 3.10).
- **ADSR:**
  - 15-bit LFSR rate prescaler (periods 9…31251) whose stop value comes from a LUT. It is not reset on a rate change, which produces the ADSR delay bug (up to ~32768 cycles).
  - 5-bit LFSR exponential divider: 1/2/4/8/16/30 with breakpoints `$FF/$5D/$36/$1A/$0E/$06/$00`.
  - Sustain matches both nibbles.
  - After a gate edge the old rate still selects the period and step kind (gate on: 2 cycles, gate off: 1; fitted). The cycle after the gate-on hold compares against the decay period but steps as attack ("a single cycle at decay rate", env_test readme), so an attack match due then is missed for a whole prescaler wrap.
  - Decay and release steps, and the thaw of a frozen `$00`, see the direction one cycle late; attack steps land 2 cycles after the match and keep the direction seen at the match, so a gate off in between still steps up (fitted).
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
- **6581 filter:** a die-structured state-variable filter. Its integrators are NMOS inverter op-amps plus a VCR, solved per cycle through tables. It distorts, and its resonance is weak. The VCR is an EKV transistor whose current is divided by `1 + θ·Vov` (mobility degradation, `Vov` the pinch-off voltage over the lower of its terminals). This bends the cutoff-vs-FC curve the way the oracle's does. Each integrator's leak is a snake: an EKV transistor whose gate is fixed at the filter amp's centre plus `snake_pinch` (0.6 V, a fixed `placeholder`), so its conductance grows with the signal swing. This lifts the resonant cutoff on loud signals (×2.8 from sustain 2 to F at FC 256, res 15) as the oracle's does. θ and the snakes' small-signal resistances are fitted with the filter stage. See [Close the 6581 filter FC/mode residual](../sidra-impl/issues/95-m5-fit-filter-fc-mode-residual.md). The FC DAC's gate drive is capped at a fixed 6.0 V (`fc_ceiling`, a `placeholder`), which flattens the cutoff above FC 1792 as the oracle's does. See [Flatten the 6581 cutoff at the top of its range](../sidra-impl/issues/101-m5-filter-cutoff-span.md). The HP summer's and resonance amp's outputs follow with a first-order lag (`opamp_tau`, a finite op-amp bandwidth), and the summer's resonance feedback grows with FC by `1 + res_slope·fc/2047`, on its AC part only (above a 20 Hz running average), so the filter's DC level stays independent of FC. Together they make the resonance rise with the cutoff as the oracle's does. Both are fixed `placeholder`s (τ 1.5 µs, `res_slope` 0.8): a joint fit traded the rise away. See [Raise the 6581 resonance rise at high cutoffs](../sidra-impl/issues/102-m5-filter-resonance-slope.md).
- **6581 volume and voice levels:** the four VOL legs MUST be weighted binary, with the die legs' total conductance. The die values step only 0.7× at 7→8, against the datasheet's linear volume and the oracle. The voices' zero code (`voice_dc`), DC level and range, and the amp's gain and swing are fitted to the oracle (`dac_dc`), with silent voices above the amp's centre. The oracle's zero code differs from `zerolevel`'s 0x380 (6581R4AR). See [Close the 6581 dac_dc fit gap](../sidra-impl/issues/87-m5-fit-dac-dc-structure.md). The registry holds a mixer amp curve per connected-input count (the direct inputs plus the selected modes, 0–7), since the oracle's mixer moves with that count more than one curve allows. Until a per-count fit improves T2, every count carries the one curve `dac_dc` and `distortion` fit. See [Fit the 6581 mixer curve per input count](../sidra-impl/issues/104-m5-mixer-per-count-fit.md).
- **6581 envelope DAC:** the ladder ratio and a code-0 leak are fitted to the oracle (`env_dac`, after the last `dac_dc`, on the amps that ship): the voice's output is `leak + (1 − leak)·ladder(code)` of the waveform, so a released voice stays faintly audible, as the oracle's does. A muted voice outputs nothing, leak included, as the oracle's mute does. See [6581 envelope DAC low codes (Warhawk #2)](../sidra-impl/issues/111-m5-mixer-amp-envelope-shape.md).
- **8580 filter:** a near-linear state-variable filter with op-amp saturation. The cutoff comes from the 12-bit FC DAC scaled by the φ2 clock (about 4 % difference between PAL and NTSC). Resonance comes from the 8-switch network.
- **Board stage:** a separate per-chip stage in `sidra-sid`:
  - 10 kΩ/1 nF low-pass (≈16 kHz);
  - DC-blocking high-pass (≈16 Hz, fitted);
  - emitter follower;
  - 1 kΩ pull-down (6581 only).

  The board type follows the model by default (6581 → 250407/250425, 8580 → 250469) and MUST be overridable. Mixing happens after the board stages.
  The board is powered with the chip, so when audio starts its capacitors MUST already hold the steady state of the chip's current output; a steady chip then opens silent, not with a DC step. See [Close the analog lsd gap](../sidra-impl/issues/115-m5-analog-lsd-gap.md).
- EXT IN MUST be grounded.

**Parameter registry**

- The registry is Rust const data in `sidra-sid`, with one struct per model and board. There is no runtime parsing.
- Every value MUST carry a provenance tag (`die`, `measured`, `documented`, `fitted` or `placeholder`) plus its source. This is the one canonical set (Constitution L1, 1.0.1); ticket 12's `fact` is now `documented`. See [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md).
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
- **Optimizer:** argmin (Nelder–Mead/LM) with fixed seeds and the real `sidra-sid` in the loop. Oracle captures are cached in `.cache/` by content hash. No Python.
- **Output:** `sidra-sid/src/params/fitted.rs`, with exact f64 literals tagged `fitted` (source `fit:<group>`). The header records:
  - the oracle versions;
  - the harness and stimulus hashes;
  - the loss per group.

  A stage that misses its target is still written, but tagged `placeholder` and reported.
  The runtime normally keeps its pre-fit value for such a stage. The registry MAY adopt a missed stage's values when T2 improves with them; they keep the `placeholder` tag. The 6581 filter stage is adopted this way (issue 100), with its amp centred on the mixer amp as in the fit.
- **6581 filter stimuli:** noise on voice 1, filtered alone (`$x1`) and with voices 2–3 silent but filtered (`$x7`), across RES 0–15 and several cutoffs.
- **Stage targets:** the numeric target of each fit stage, derived from the T2 spread, MUST be set in M5's first backlog issue (§5). See [Spec review gaps](issues/25-spec-review-gaps.md).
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
- Licensed measured datasets, if any arrive, become extra presets tagged `measured`. Their data goes in `data/measured/<dataset>/` with `LICENSE` and `SOURCE.md`. See [Requesting licenses](issues/16-requesting-dataset-licenses.md).

**Fidelity**

- `Fidelity::Full` is the default and the only setting T0–T2 verify.
- `Fidelity::Fast` evaluates the analog stage every 4th cycle. It MUST only be selected explicitly, never automatically.
- Fast's looser T2 bound MUST be set from measurements before M6 closes (§4.4, §5). See [Spec review gaps](issues/25-spec-review-gaps.md).

**Required optimizations**

- Multi-SID chips are clocked in lock-step.
- Analog tables are shared per model and preset.
- Tables are built off the audio path.

An integer-index filter is noted as a possible later optimization. See [Performance budget](issues/18-performance-budget-and-headroom.md).

### 3.11 Multi-SID mixing and output layout (`sidra-player`)

Source: [Multi-SID mixing and output channel layout](issues/19-multi-sid-mixing-and-output-layout.md).

- **Chip count:** 1–15 SIDs, clocked in lock-step. The performance budget is guaranteed for ≤3 chips only; beyond that it is best effort.
- **Output:** always interleaved stereo. A single SID is centered.
- **Panning:** only the file's own panning or mono, in the API and the CLI. The `custom list` override from ticket 19 is dropped. See [Spec review gaps](issues/25-spec-review-gaps.md).
  - v5 hints MUST be honored exactly as in the spec's tables (layout Standard / L/C/R / Center First / Fully Centered × mode Direct / Reverse / Group / Spread).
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

  An unknown entry (a `0:00` or malformed embedded entry, or a `0:00` or missing database entry) falls through to the next source.
- **Finding the database:** search in this order. Never fetch it from the network.
  1. `--songlengths PATH`;
  2. `$SIDRA_SONGLENGTHS`;
  3. the config's `songlengths`;
  4. walking up from the tune's folder to find `DOCUMENTS/Songlengths.md5`.

  A named database (1–3) that is missing, or any database that does not parse, is invalid input (exit 3) naming the file and line. Finding none by walking up is not an error.

  In the browser, the user uploads the database once and it is cached in IndexedDB.
- **MD5 format:** only the new format (HVSC #68 and later), the MD5 of the whole file including any v5 table. The old format and `.ssl` files are not supported. The first line MUST be `[Database]`, and one malformed line or old-format attribute rejects the whole database. It is capped at 64 MiB. For a repeated MD5 the first entry wins; songs past the last entry are unknown and extra entries are ignored.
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

  Both are Kaiser-windowed sincs for 96 dB rejection, flat to 20 kHz within ±0.1 dB. Stage 2's stopband starts at the output rate − 20 kHz, so aliases land only above 20 kHz. It interpolates linearly between 256 phases, driven by an exact integer clock accumulator. The resampler is causal with a fixed group delay: after N cycles exactly ⌊N·rate/clock⌋ samples exist. Coefficients come from `sidra_sid::math`, so output is bit-identical on every target.
- **Native real-time path:**
  - `cpal` (CoreAudio/ALSA/WASAPI) drives the output.
  - The emulation thread produces f32 frames into an `rtrb` SPSC ring: 150 ms capacity, 50 ms target fill, rendered 256 frames at a time and idling 2 ms while full enough. Playback starts once the target is queued.
  - The callback only copies and never allocates, locks, blocks or does I/O. It uses the device's default output config (any of cpal's 8–64-bit integer or float formats). A mono device gets (L+R)/2, and channels beyond two get silence. If the default rate is outside 8–96 kHz, the supported config nearest 48 kHz is used instead.
  - On underrun it fades the last frame linearly to 0 over 64 frames, then outputs silence, and increments an atomic counter once per short callback. `play` reports a non-zero count on stderr. Once the producer has finished and the ring has drained, the song has ended; that is not an underrun.
  - Control messages go via `crossbeam-channel`, which arrives with the `play` keys (M6, issue 56).
  - The audio device is the master clock, so there is no drift servo in v1.
- **Output rate:** the device's own rate; the player resamples to it.
- **Offline path:** single-threaded emulation → stage 1 → stage 2 → `hound`. 16-bit output gets TPDF dither from a seeded deterministic PRNG (§2.4). The offline render path is built in M5; real-time playback in M6. See [Spec review gaps](issues/25-spec-review-gaps.md).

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
| `--mute N` | mute voice N, repeatable; numbered like sidplayfp `-u` (1–3 on SID #1, 4–6 on SID #2, 7–9 on SID #3). A muted voice sounds as if its envelope were 0 but still syncs and ring-modulates. Out of range is a usage error (exit 2). Used for the T2 voice stems (§4.3). | — |
| `--songlengths` | database path | — |
| `--roms` | ROM directory | — |

`render` writes stereo WAV by default.

**`play` flags:** the same as `render` minus the output options, plus `--device NAME|INDEX` (default: the config's `device`, then the system device), `--loop` and `--quiet`. `-s` takes one subtune. `play` starts at `-s` (or the start song) and plays each subtune to its length, then the next, stopping after the last; a subtune of unknown length plays until `↓`, `q` or Ctrl-C. `--loop` repeats the subtune instead. `--duration` applies to every subtune. `--quiet` hides the display.

**`devices`** lists one output device per line: a 1-based index, the name, the default config's rate and channel count, and `(default)` on the system device. For `--device`, all digits is an index; anything else must match a name exactly. An unknown name or an out-of-range index is a usage error (exit 2) pointing to `sidra devices`.

**`play` keys** (only when attached to a terminal)

| Key | Action |
|---|---|
| `q` | quit |
| `space` | pause |
| `↓` / `↑` | next / previous subtune; `↓` on the last stops (with the loop on, wraps to the first); `↑` on the first restarts it |
| `←` / `→` | seek ±10 s, clamped at the start; past the length acts like reaching it. Seeking back restores the subtune's start snapshot and fast-forwards; the result is bit-identical to playing on from the start |
| `1` / `2` / `3` | toggle a voice's mute on the selected chip; mutes start from `--mute` and persist across subtunes and seeks |
| `c` | cycle the selected chip |
| `f` | toggle Fidelity (issue 57) |
| `l` | toggle loop |
| `?` | show or hide the key list |

In raw mode Ctrl-C quits like `q`. Without a terminal on stdin, `play` reads no keys and Ctrl-C keeps its default action. A key takes effect within the ring's 50 ms of queued audio. While paused, or seeking or loading a subtune, the device gets silence, and running short then (until the ring refills) is not an underrun.

**Display**

- A header block shows title, author, release, format and version, each chip's model and address, the clock, the current subtune out of the total, and the length with its source.
- One live status line, redrawn about 10 times a second, shows elapsed / length (`m:ss.t`, `?:??` when unknown), Fidelity, speed as × real time (audio rendered per second spent rendering, seeks and loads left out), which voices are muted, and `loop`, `paused` and `seeking…` when they apply. For example: `0:12.3 / 3:15.0  Full  1.4×  muted 1.2 on SID #1  loop`.
- Both go to stderr, only when it is a terminal; `--quiet` hides both. On exit the status line is cleared and the header stays.

**`info` contents:** header fields, MD5, load range, PSID driver location, SID addresses, models and panning, and per-subtune lengths with their sources. `info` needs no ROMs: the driver page is computed from the header. It finds `Songlengths.md5` like `render` and takes no `--duration`. `--json` follows [`docs/info_json_schema.md`](../../docs/info_json_schema.md), whose `schema` field is the version.

**System ROMs**

- The ROM directory is `--roms`, then `$SIDRA_ROMS`, then the config file, then the default `./files/ROM`.

**Configuration**

- The config file is `$XDG_CONFIG_HOME/sidra/config.toml`, falling back to `~/.config/sidra/config.toml`.
- It holds only defaults for `roms`, `songlengths`, `device`, `fidelity`, `rate` and the preset keys.
- Precedence: flags, then environment, then config file, then built-in defaults.
- It MUST start with `version = 1` (C6). A missing or other version, unknown keys, wrong types, out-of-range values, more than 64 KiB, or non-UTF-8 text is a usage error (exit 2) naming the file and key. A missing file means no settings.
- A relative path is from the config file's directory; a leading `~/` is `$HOME`. `filter` and `combined` are single presets for every chip; per-chip presets are flags only.
- Keys join the schema with their feature: `roms`, `rate`, `filter` and `combined` first, then `songlengths` (a path, resolved like `roms`), then `device` (a name, or an index from 1); `fidelity` arrives with its command.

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

Sources: [Verification strategy](issues/08-verification-and-acceptance.md), [Reference oracles](issues/05-reference-oracles.md), [Bundled CPU test suites](issues/27-bundled-cpu-test-suites.md), [PSID driver timing contract](issues/14-psid-driver-timing-contract.md), [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md), [Spec review gaps](issues/25-spec-review-gaps.md).

T0–T2 are mandatory gates. T3 is out of scope (§1.3).

- **T0 (register-write stream):**
  - The `(cycle, register, value)` SID-write stream for the first 60 s of each sampled Subtune of every corpus Tune MUST match `vsid -sounddev dump`. T0 uses the same deterministic sample as T2: at most 20 subtunes per tune (§4.6).
  - Equality means the same (register, value) sequence and exact cycle gaps within each play call. One constant cycle offset per subtune is allowed for when calls start.
  - Multi-SID tunes compare the merged stream, because VICE's dump has no chip id.
  - Spec-vs-vsid exemptions MUST be kept in `verification/t0-exemptions.toml`, one entry per tune and subtune: `{reason, spec section, start offset}`.
  - The derived v5 file has no VICE reference: its merged write stream MUST equal sidra's own stream for its v4 original. Its panning is checked by unit tests against the spec tables.
- **T1 (CPU, machine and digital SID suites):** 100 % pass of the in-scope tests of the bundled CPU suites (Dormann, nestest, Lorenz) and of every exitcode test in the VICE CPU, CIA, interrupts and SID testprogs, across old and new CIA and 6581 and 8580. Each suite's harness is:
  - **Dormann** (`6502_functional_test`, `6502_decimal_test`, `6502_interrupt_test`): runs on a bare flat-64K bus. It passes when the PC traps at the success label taken from the `.lst`, and any other self-loop fails. The decimal test checks only the flags NMOS defines. The interrupt test uses a harness IRQ/NMI feedback port.
  - **nestest:** runs in automation mode, with the PRG mapped at `$8000` and `$C000` and execution starting at `$C000`. Every step MUST match the pinned `nestest.log` in PC, A, X, Y, P, SP and the `CYC` cycle count, illegal opcodes included.
  - **Lorenz:** after a cold boot, each PRG runs on its own. ROMs come from the normal ROM directory lookup (§3.14), which defaults to the tracked `files/ROM/`. It passes when the KERNAL `LOAD` trap at `$FFD5` fires, and fails on a wait for a key at `$FFE4` (`GETIN`) or at the cycle limit. `CHROUT` (`$FFD2`) output is captured for diagnostics.
  - **VICE testprogs:** pass/fail is read from `$D7FF` (`$00` pass, `$FF` fail), with per-test cycle limits and options from `testbench/x64sc-testlist.txt` (the list generated for VICE's cycle-exact x64sc).
  - VIC screenshot, analyzer and interactive tests are excluded.
  - **Exclusions:** "100 %" means 100 % of the tests not excluded. [`verification/suites.toml`](../../verification/suites.toml) is the single T1 exclusion record, including a `[vice-testprogs]` entry; the VICE testprogs themselves stay pinned in `oracles.toml`. Every `excluded` entry MUST give a reason.
    - **Out of scope:** approved by the scope decision itself. Examples are Dormann `65C02_extended_opcodes_test` ("65C02 only; the 6510 is NMOS") and the D64-only testprogs ("needs disk; disk emulation out of scope"), which are filled in at M2.
    - **Exemption** of an in-scope test: MUST have the user's explicit approval each time. Lorenz `branchwrap` ("corrupt in the 2.15 distribution") is the first.

    See [Bundled CPU test suites](issues/27-bundled-cpu-test-suites.md) (with its amendment) and [Spec review gaps](issues/25-spec-review-gaps.md).
  - T1 is the authority for the open host-timing details: the CIA pipeline, the ANE/LXA constant and the `$01` latency (§3.1–3.3).
  - The 167 SID exitcode tests check OSC3/ENV3 against tables from the VICE testprogs. Values taken from them are tagged `documented` and cite the testprog README and its revision. They are not real-chip evidence under U9. See [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md).
- **T2 (audio against reSIDfp):** our render against the pinned reSIDfp render, or the VICE vsid mix where it agrees better (driver timing, §4.3), gated per subtune against the reSID-vs-reSIDfp spread (§4.3).
  - Only one preset per model is gated: the 6581 pinned preset and the 8580 defaults. Chip variance is never gated.
  - Multi-SID tunes compare mono mixdowns.

### 4.2 Oracles and pinned versions

Sources: [Calibrating T2 audio tolerances](issues/13-calibrating-t2-audio-tolerances.md), [Recalibrating T2 tolerances on the files/ corpus](issues/24-recalibrating-t2-on-files-corpus.md), [T2 calibration README](../../scripts/t2-calibrate/README.md), [Reference oracles](issues/05-reference-oracles.md).

| Oracle | Version / source | Used for |
|---|---|---|
| VICE | 3.10 (headless, reSID only), built from a SHA-256-pinned source tarball into `.tools/vice-3.10/` | T0 dumps (`-sounddev dump`), T1 reference behavior, T2 driver-timing mix renders (`render-vice.sh`) |
| sidplayfp | 2.16.2, built from a SHA-256-pinned tarball into `.tools/sidplayfp-2.16.2/` | T2 renders |
| libsidplayfp | 2.16.1 (same build) | T2 renders, fit harness |
| VICE testprogs | SVN `svn.code.sf.net/p/vice-emu/code/testprogs`, pinned revision 46460; only the subset the gates use (`CPU`, `CIA`, `interrupts`, `SID`, `vsid`, `testbench/x64sc-testlist.txt`, `testbench/vsid-testlist.txt`, about 19 MB) is exported into `.cache/vice-testprogs-r46460/` and pinned by a tree hash: the SHA-256 of the sorted `shasum -a 256` manifest (svn exports are not byte-reproducible as tarballs) | T1 |
| Dormann 6502 tests | [Klaus2m5/6502_65C02_functional_tests](https://github.com/Klaus2m5/6502_65C02_functional_tests); GPL-3.0, committed as test data in `verification/suites/dormann/` (not linked into sidra) | T1 (M1) |
| nestest | Kevin Horton; no license stated, so fetched by SHA-256 into `.cache/suites/nestest/` and never committed; the pinned `nestest.log` has `CYC` and `PPU` columns | T1 (M1) |
| Lorenz suite | 2.15 (public domain), committed in `verification/suites/lorenz/` | T1 (M2) |
| Python venv | numpy 2.3.5, scipy 1.16.3, `python@3.13` | T2 metrics |

- VICE, the testprogs and sidplayfp MUST be recorded in `verification/oracles.toml` (version, source, SHA-256; tree hash for the testprogs). The installer MUST verify them (Constitution E1, U2). See [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md).
- Every CPU test suite MUST be recorded in [`verification/suites.toml`](../../verification/suites.toml) with its source, license, scope, exclusions and gate. Committed suites are pinned by git content, and fetched ones by SHA-256. See [Bundled CPU test suites](issues/27-bundled-cpu-test-suites.md).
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
- **Assets:** the Dormann and Lorenz suites are committed as test data. The VICE testprogs, nestest and the oracle renders are fetched or regenerated by script into gitignored `.cache/` and `.tools/`. Of the renders, only metrics and hashes are committed, never WAVs.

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
| `spread-6581.csv` | single-SID 6581, PSID and RSID | 187 |
| `spread-8580.csv` | single-SID 8580, RoboCop 3 only | 20 |
| `spread-multisid.csv` | 2SID/3SID mono mixdowns | 24 |

**Per-subtune relative gates** (emulator vs reSIDfp, relative to that subtune's spread)

- SNR ≥ spread − 3 dB.
- LSD ≤ spread + 0.5 dB.
- `env_act` mean ≤ spread + 1 dB.
- `env_act` p95 ≤ spread + 2 dB.

Both the relative and the absolute envelope gates use `env_act_*`. See [Spec review gaps](issues/25-spec-review-gaps.md).

**Corpus floors per model** (from ticket 24; these supersede ticket 13's absolute floors)

| Floor | 6581 | 8580 | Multi-SID |
|---|---|---|---|
| SNR (dB) | ≥ 1.5 | ≥ 1.5 | ≥ 1.5 |
| LSD (dB) | ≤ 5.4 | ≤ 3.6 | ≤ 5.0 |
| `env_act` mean (dB) | ≤ 5.0 | ≤ 4.0 | ≤ 6.4 |
| `env_act` p95 (dB) | ≤ 14.5 | ≤ 8.8 | ≤ 12.0 |

**Corpus medians:** SNR ≥ 10.7 dB and LSD ≤ 2.75 dB.

**Exclusions:** degenerate subtunes are excluded from every T2 gate. See [Spec review gaps](issues/25-spec-review-gaps.md).

**Harness:** `cargo xtask verify t2` renders the mix and the solo voice stems (other voices `--mute`d) with sidra at `--clock pal` (the references' `-vpf`), scores them with `scripts/t2-calibrate/metrics.py --sidra`, and applies the gates above to the non-degenerate PSID rows of `spread-6581.csv`. Failures tracked by an open issue are listed in `verification/t2-known.toml`. A listed failure passes; a listed entry that passes fails the gate. Tunes the reference cannot judge are listed there as `[[excluded]]` with their reason; they are neither rendered nor judged, nor counted in the medians. sidra's player output has the polarity of sidplayfp's renders: a rising saw ramps up.

**Driver timing:** both spread references come from sidplayfp, whose PSID driver calls play several milliseconds away from `vsid`'s, which sidra follows (§3.7, T0). Since the accumulators run freely across note changes, that offset alone makes some subtunes uncorrelated with reSIDfp (SNR ≈ 0) while matching `vsid`. sidra's mix is therefore also scored against the VICE vsid mix (`render-vice.sh`, required), which is forced to PAL like the reSIDfp renders (`-pal -keepenv`; without `-keepenv` an NTSC header wins, see [vsid NTSC references](../sidra-impl/issues/112-m5-vice-ntsc-references.md)). Per subtune, every gated metric comes from whichever reference gives the higher SNR, and the gate line names it (`(reSIDfp)` or `(vsid)`); the medians use the same values. `vsid` renders no stems, so its envelope metrics compare sidra's stems with the reSIDfp stems at the mixes' RMS loudness ratio, because the least-squares gain collapses where the mixes are uncorrelated. sidplayfp's driver also offsets single voices by a few milliseconds, so each stem is first shifted by the lag, within ±5 ms, that maximizes the cross-correlation of the two 1 ms RMS envelopes ([Last Ninja 2 T2 failures](../sidra-impl/issues/113-m5-last-ninja-2-t2.md)); the reSIDfp-side metrics and the spread are not shifted. See [PSID driver timing in T2](../sidra-impl/issues/99-m5-psid-driver-timing.md).

**vsid replay:** vsid's driver calls play a few cycles early (§3.1, a T0 exemption). In some subtunes that shift leaves the chip in a state that no hardware-timed driver reaches. In Last Ninja 2 #4, for example, a noise-drum frequency write lands 3 cycles away from the gate, so every later hit renders differently. The subtunes listed in `verification/t2-replay.toml` (`tune`, `subtune`, `issue`, `reason`) are therefore rendered as a replay rather than played on sidra's machine. vsid's SID-write stream is dumped with the vsid reference's settings (forced PAL, seed 1) into `.cache/t2/vsid-dump/`. The stream is then replayed, mix and stems, into the chip of sidra's machine where the subtune starts. Replaying sidra's own dump this way reproduces `sidra render` bit for bit. The gates are unchanged, and the gate line names the replay (`(vsid replay, <issue>; vsid)`). The machine's own timing stays covered by T0 and T1. See [Last Ninja 2 T2 failures](../sidra-impl/issues/113-m5-last-ninja-2-t2.md).

**Self-regression** against reSIDfp: SNR ≥ 40 dB and LSD ≤ 0.6 dB (ticket 24, superseding ticket 13's 45 dB / 0.3 dB).

**8580 caveat:** the 8580 floors rest on one tune and MUST be revisited when more 8580 tunes arrive.

**v5 test file:** sidplayfp 2.16 can't render `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid`. Its T2 reference is its v4 original, which has identical song data. Its panning is checked by unit tests against the v5 spec tables. For T0, see §4.1.

### 4.4 Checks outside the gated default

- **`Fidelity::Fast`:** one sanity check against a looser T2 bound, and the same hash on native and WASM. The bound MUST be set from measurements before M6 closes. See [Performance budget](issues/18-performance-budget-and-headroom.md) and [Spec review gaps](issues/25-spec-review-gaps.md).
- **Non-default presets:** the fit-loss targets are checked in `xtask fit --check`, plus a smoke render: no NaN, output within bounds, and the same hash on native and WASM. See [Chip variation presets](issues/22-chip-variation-presets.md).

### 4.5 Performance budget

Sources: [Performance budget](issues/18-performance-budget-and-headroom.md), [Spec review gaps](issues/25-spec-review-gaps.md), Constitution P1–P4 and U11.

| Target | 1 SID | 3 SIDs |
|---|---|---|
| Native, Apple M4 Max | ≥ 20× real time | ≥ 10× real time |
| Browser AudioWorklet, slowest target (see below) | ≥ 2× average, p99 per 128-frame render call < 2.67 ms | same |

- The budget is guaranteed for ≤ 3 SIDs only.
- **Native reference:** native budgets are measured on an Apple M4 Max. Every benchmark baseline MUST record its machine.
- **Worklet measurement:** the slowest target is approximated by wasm in a Worker under 6× CDP CPU throttling. The benchmark records the time of each 128-frame render call, and the gate is p99 < 2.67 ms (128 frames at 48 kHz). A manual check that the real worklet has no underruns stays. See [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md).
- **Spike baseline** (Apple M4 Max, `prototype/perf-budget`):
  - 1 SID: 26× native, 6–9× in the worklet, 3.2× on the throttle proxy;
  - 3 SIDs: 13× native, 6× in the worklet, 1.5× on the throttle proxy;
  - 3 SIDs at Fast: 3.6× on the throttle proxy.
- The analog stage is about 72 % of the per-cycle cost.

### 4.6 Corpus

Sources: the [map](map.md), [Multi-SID mixing](issues/19-multi-sid-mixing-and-output-layout.md), [Recalibrating T2 tolerances](issues/24-recalibrating-t2-on-files-corpus.md), [v5 README](../../files/v5/README.md).

- Every `files/**/*.sid` is the T0–T2 verification corpus. It has 26 tunes:
  - single-SID PSIDs in `files/`, two of them NTSC (below);
  - RSIDs Myth, Arkanoid, RoboCop and Analoque (2SID at `$D500`);
  - 2SID Phonky and Super Mario Bros 64;
  - 3SID Acid Storm and Devil's ReSIDence;
  - the 8580 tune RoboCop 3;
  - our derived v5 file `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid` (L/C/R, Direct, 3 SIDs at `$D400/$D420/$D440`). Replacing it with a genuine HVSC v5 tune is a later backlog item, not a gate.
- System ROMs are in `files/ROM/`.
- For T0 and T2, tunes with more than 20 subtunes use a deterministic, evenly spaced sample that includes the start song.
- Supremacy (clock "unknown") renders as PAL.
- The NTSC PSIDs, from HVSC (byte-identical on the `hvsc.c64.org`, `hvsc.etv.cx` and `prg.dtu.dk` mirrors, fetched 2026-12-10; SHA-256 in `files/corpus.sha256`):
  - `Decathlon.sid` — `MUSICIANS/L/Lieblich_Russell/Decathlon.sid`, VBI, 5 subtunes;
  - `Forbidden_Forest.sid` — `MUSICIANS/N/Norman_Paul/Forbidden_Forest.sid`, CIA, 18 subtunes.
- T0 checks NTSC tunes at their own clock (`vsid` dumps at the header's clock). T2 keeps its pinned PAL render (`-vpf`, §4.2): NTSC tunes join `spread-6581.csv` as PAL renders, and sidra renders them at `--clock pal`, so NTSC audio is not gated beyond T0's write timing. Decathlon is excluded from T2: sidra matches `vsid` write-for-write at PAL, but sidplayfp's forced PAL plays it differently ([NTSC corpus tunes](../sidra-impl/issues/91-ntsc-corpus-tunes.md)).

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

Sources: [Spec-to-tickets slicing](issues/23-spec-to-tickets-slicing.md), as amended by [Spec review gaps](issues/25-spec-review-gaps.md) and [Bundled CPU test suites](issues/27-bundled-cpu-test-suites.md).

| # | Scope | Closing gate |
|---|---|---|
| M0 | workspace, `xtask`, oracle tooling, `verify` skeleton | workspace builds for native and wasm32; fmt, clippy and the coverage job pass; the installer verifies `verification/oracles.toml`, reruns the oracles 3 times and recomputes `spread-*.csv`, with every row's metrics within twice the largest rerun-to-rerun delta |
| M1 | 6510 CPU including illegal opcodes (§3.1) | T1 Dormann and nestest (bare bus) |
| M2 | bus, PLA, CIAs, VIC timing without video, cold boot to `READY.` (§3.2–3.5) | T1 Lorenz, plus the VICE CPU, CIA and interrupt testprogs; boot reaches `READY.` |
| M3 | PSID driver and `sidra dump` (§3.6–3.7) | T0 on all single-SID PSIDs |
| M4 | SID digital part: oscillators, envelopes, OSC3/ENV3 (§3.9) | T1 SID testprogs (6581) |
| M5 | 6581 analog part (DAC, filter, distortion), fit pipeline, and the basic offline render path (resampler and WAV writer) (§3.10, §3.13) | T2 on the PSID subtunes of the 6581 baseline, and `fit --check` |
| M6 | real-time `play`, `info`, song lengths and the rest of the CLI (§3.12–3.14) | CLI acceptance tests and native performance ≥ 20× (1 SID) |
| M7 | RSID, 8580 and Chip presets (§3.8, §3.10) | T0 and T2 for RSID (including the RSID subtunes of the 6581 baseline) and 8580, plus T1 SID tests (8580) |
| M8 | multi-SID: panning, stems, v5 (§3.11) | T0 and T2 multi-SID, plus performance ≥ 10× with 3 SIDs |
| M9 | WASM, AudioWorklet, `window.sidra` (§3.15) | bit-identical hashes across native and WASM, plus the worklet budget |

**Ordering**

- M0 → M5 MUST run strictly in sequence.
- Then M6, M7 and M8 MAY run in parallel.
- M9 depends only on M6.

**Required milestone outputs** (see [Spec review gaps](issues/25-spec-review-gaps.md) and [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md))

- M0 MUST record the rerun tolerance used by its oracle check (`verification/spread-tolerance.toml`, written by `cargo xtask spread rerun`).
- M0 MUST pin the Songlengths.md5 and VICE dump format copies in `docs/`, from the HVSC `DOCUMENTS/Songlengths` description and the VICE manual's sound-dump section at the pinned VICE version (Constitution C10). The manual does not define the dump line format, so the VICE copy adds a marked black-box observation of the pinned `vsid` binary (`docs/VICE_sound_dump_format.txt` §2).
- M5's first backlog issue MUST set the numeric fit-stage targets, derived from the T2 spread (§3.10).
- The Fast-mode T2 bound MUST be set from measurements before M6 closes (§4.4).

**Process**

- Each milestone splits into backlog issues in `.scratch/sidra-impl/issues/`, each sized for one agent session.
- Issues are labeled `ready-for-agent` or `ready-for-human` (`AGENTS.md`; this replaces ticket 23's `needs-human`) and built with the `tdd` skill (Constitution U1).
- A milestone issue is closed by its gate.
- Once the user has reviewed this spec, the map is closed with a final Decisions line pointing to the spec, and then the backlog is generated.

---

## 6. Open risks and known gaps

- **Analog accuracy is relative only.** It is fitted to reSIDfp, so the 6581 distortion, the 8580 filter, output polarity, the ~16 Hz high-pass and the combined waveforms (N+P never sampled) have no hardware ground truth. See [SID measurement data](issues/11-sid-measurement-data-sources.md) and [Sourcing measurement-only SID parameters](issues/12-sourcing-measurement-only-parameters.md).
- **Dataset license requests are held.** Four drafts ([assets](assets/16-license-requests.md)) are unsent by the user's choice. If a license is granted, measured presets can be added (see the [map](map.md), "Not yet specified").
- **The 8580 baseline rests on one tune** (RoboCop 3, 9 non-degenerate subtunes). See [Recalibrating T2 tolerances](issues/24-recalibrating-t2-on-files-corpus.md).
- **No genuine HVSC v5 tune exists yet.** The v5 case uses our derived file until one does; swapping one in is a backlog item. See the [v5 README](../../files/v5/README.md).
- **Phone performance is tight.** 3 SIDs at Full measured only 1.5× on the throttled proxy, below the ≥ 2× worklet budget, which makes Fast the expected mitigation. CDP throttling doesn't reach the worklet thread, so the budget is checked on a throttled Worker plus a manual worklet check (§4.5). See [Performance budget](issues/18-performance-budget-and-headroom.md).
- **Local toolchain:** this machine's rustup `stable` toolchain was broken during the spikes. See [Browser player shape](issues/15-browser-player-shape.md).

---

## 7. Review notes

### 7.1 Resolved review notes

The 24 review notes of the first draft were resolved in [Spec review gaps](issues/25-spec-review-gaps.md). Notes 2–5, 23 and 24 were housekeeping (commit `6c2a0e5`): tickets 05, 08 and 17 were amended, the stale map lines were fixed, and [`docs/SID_file_format_v5.txt`](../../docs/SID_file_format_v5.txt) was added as the normative copy. The other decisions are folded into §2–§5 above.

### 7.2 Resolved consistency follow-ups

The 8 notes found while folding in ticket 25 were resolved in [Spec consistency follow-ups](issues/26-spec-consistency-follow-ups.md) (Constitution 1.0.1) and are folded into §1.2, §2.6, §3.3, §3.10, §4 and §5.

### 7.3 Resolved test-suite notes

The 2 notes found while folding in [Bundled CPU test suites](issues/27-bundled-cpu-test-suites.md) (the T1 exclusion record and the Lorenz ROM path) were resolved by its amendment (commit `c72d164`) and are folded into §4.1.

### 7.4 New contradictions and gaps

None found.

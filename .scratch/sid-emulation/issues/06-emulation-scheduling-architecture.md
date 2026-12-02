# Emulation scheduling architecture: how components are clocked and connected

Type: grilling
Status: resolved
Blocked by: 01, 02, 10

## Question

How is the **Host machine** clocked and wired: strictly cycle-stepped (every chip ticks each φ2 cycle) vs event-driven/catch-up (chips run lazily until next bus access), how the CPU yields per cycle (state machine vs per-instruction with cycle callbacks), how BA/RDY stalls and IRQ/NMI lines propagate, the bus/memory-map abstraction (PLA banking, I/O dispatch, multi-SID mapping), and what determinism guarantees the core gives (bit-identical output for a given **SID file**, **Subtune** and settings)?

## Answer

Decided with the user (grilling, 2026-12-01, two rounds). All recommendations accepted.

- **Clocking:** strict φ2 cycle-stepped loop — VIC (BA/AEC), CPU, both CIAs and the `$01` port advance every cycle. The **SID** is catch-up clocked: advanced to the current cycle before any SID read/write and at each audio-buffer boundary (output-equivalent to per-cycle ticking).
- **CPU:** per-cycle state machine; each step performs exactly one bus access, so RDY stalls mid-instruction, penultimate-cycle IRQ polling and DMA-sensitive illegal opcodes are exact.
- **Signals:** IRQ (VIC + CIA1) and NMI (CIA2 + RESTORE, edge-triggered) are wired-OR lines in a per-cycle signal struct; BA comes from the VIC and stalls the CPU on its next read cycle.
- **Bus:** one concrete C64 bus with static dispatch; PLA banking from `$01` with EXROM/GAME fixed high (no cartridges); I/O dispatched by page in `$D000–$DFFF`; a SID mapping table covering `$D400–$D7FF` mirrors and 2SID/3SID addresses; test-only `$D7FF` exit-code register enabled by config.
- **Determinism:** bit-identical output across native and WASM for a given **SID file**, **Subtune**, settings and seed — no wall-clock state, seeded randomness only, plain IEEE float ops without FMA, own implementations/tables for transcendental functions. See `docs/adr/0002-bit-identical-output-across-targets.md`.
- **Driving:** single-threaded, pull-driven core (`render(&mut [f32])`-style); the core runs cycles until the resampler has produced the requested samples; no threads inside the core.
- **Chip revisions:** runtime enums — CIA 6526/6526A per chip, VIC 6569/6567R8/6567R56A, **SID model** per chip.
- **Observability:** optional observer emitting the `(cycle, addr, value)` SID-write stream (optionally all I/O) for T0, zero-cost when disabled.
- **Power-on state:** defaults mirror VICE x64sc (RAM init pattern, `$01` bit 6–7 fade timing, CIA/VIC reset state) as documented, overridable parameters; RAM randomization only with an explicit seed.
- **Boot:** every **Tune** (PSID and RSID) starts from a real KERNAL rev 3 cold boot to the BASIC idle loop before the tune is loaded and the PSID driver / RSID entry takes over; no snapshots.
- **Time base:** one u64 φ2 cycle counter since power-on drives scheduling, SID catch-up, the observer and seeking; seek/fast-forward = run with audio muted.

Basis: [SID chip internals](01-sid-chip-internals.md), [Host machine timing](02-host-machine-timing.md), [SID file player environment](03-sid-file-player-environment.md), [Implementation language](10-implementation-language-for-wasm.md).

**Amendment (2026-12-02):** amended by [Spec review gaps](25-spec-review-gaps.md); see its answer.

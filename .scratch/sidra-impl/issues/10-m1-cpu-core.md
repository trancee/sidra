# Build the per-cycle 6510 core with legal load, store and ALU opcodes

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M1
Blocked by: [01-m0-milestone.md](01-m0-milestone.md)

## What

Implement the CPU as a per-cycle state machine with exactly one bus access per step, behind a bus trait. Cover the addressing modes and the legal load, store, transfer, logic, arithmetic (binary), compare and increment/decrement opcodes, including dummy reads. Follow the per-cycle tables in `docs/64doc.txt`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Each implemented opcode has a cycle-trace test (address, R/W and data per cycle) taken from `docs/64doc.txt`.
- [x] Page-crossing penalties and dummy reads appear in the traces.
- [x] Any byte stream executes without a host panic (property test, S2).
- [x] 100 % line and region coverage for `sidra-cpu` (U3).

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)

## Resolution

- `crates/sidra-cpu/src/lib.rs`: a `Bus` trait (`read`, `write`), public `Regs`, and `Cpu::{new, step, at_boundary, halted}`. Each `step` is one cycle with exactly one bus access.
- Scope: the whole `cc=01` group (ORA AND EOR ADC STA LDA CMP SBC; ADC and SBC binary only), LDX LDY STX STY CPX CPY BIT, the transfers, INX INY DEX DEY, the flag set and clear instructions, and NOP `$EA`.
- Modes: imm, zp, zp,X, zp,Y, abs, abs,X, abs,Y, (zp,X) and (zp),Y. Reads add a cycle only on a page cross. Writes always do the dummy read at the unfixed address. Zero-page indexing wraps, and implied instructions do a dummy read of PC.
- Unimplemented opcodes never panic. The CPU halts with `halted() == Some(opcode)` and keeps reading PC, one access per step. Issues 11 and 12 fill in the remaining opcodes.
- Tests:
  - `tests/trace.rs` (S1): per-cycle traces, as literal tables from `docs/64doc.txt`, with and without page crosses.
  - `tests/results.rs` (S2): worked examples for registers and flags.
  - `tests/robustness.rs` (S3): the halt contract, plus a `proptest` property (256 cases, random 64K memory and registers, 1000 cycles) asserting no panic and one access per cycle.
- Mutation checks: each of these turns a test red: dropping the write dummy read, the page fix, the X add in (zp,X), halting, overflow, the TXS flags, or the CMP carry.
- SingleStepTests (Tom Harte, MIT) is deferred to the M1 gate (issue 09) for full-opcode verification.

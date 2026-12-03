# Add the RMW, stack, branch, jump and decimal-mode opcodes

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M1
Blocked by: [10-m1-cpu-core.md](10-m1-cpu-core.md)

## What

Add read-modify-write with the double write, branches (taken and page-crossing timing), JSR/RTS/RTI/BRK, the stack opcodes, and NMOS decimal-mode ADC/SBC.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The RMW traces show the dummy write of the old value before the new one.
- [x] Branch traces cover not taken, taken, and taken with a page cross.
- [x] Decimal-mode results and the NMOS-defined flags match `docs/64doc.txt` for every A/operand/carry combination (exhaustive test).
- [x] Every legal opcode is now implemented.
- [x] Opcode decode uses a 256-entry table generated at compile time from the `const fn` match, which stays the single source of truth (decided after PR #9). A throwaway A/B on random programs measured native mixed 5.2 → 4.4 ns/cycle and wasm under Node 6.2 → 5.8 ns/cycle, with implied-only unchanged. All S1–S3 tests stay green.

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)

## Resolution

- `crates/sidra-cpu/src/lib.rs` now implements all 151 legal opcodes. New in this issue:
  - RMW (ASL, LSR, ROL, ROR, INC, DEC) in accumulator, zp, zp,X, abs and abs,X modes, with the dummy write of the old value. abs,X always does the fix-up read.
  - Branches: 2 cycles, 3 when taken, 4 when taken across a page (the 4th reads at the unfixed PCH).
  - PHA, PHP, PLA, PLP, JSR, RTS, RTI, BRK, JMP abs, and JMP ind wrapping within the page at `$xxFF`.
  - NMOS decimal ADC and SBC.
- P register: PHP and BRK push P with B and bit 5 set. PLP and RTI force bit 5 on and B off. BRK only fetches the `$FFFE` vector; interrupt hijacking is issue 13.
- Decode uses a compile-time `static` table built from the `const fn decode_opcode`. Under `cfg(coverage)`, `decode` calls the `const fn` directly, so the 100 % coverage gate shows that the behavior tests reach every decode arm.
- Tests:
  - S1 `tests/trace.rs`: RMW (with and without page crosses), every branch (not taken, taken, page cross both directions), and stack and jump traces.
  - S2 `tests/results.rs`: shifts and rotates, memory RMW, pulled P, PLA, JSR/RTS, BRK/RTI, branch and JMP targets, and decimal worked examples.
  - S4 `tests/decimal.rs`: decodes the uuencoded `dadc`, `dsbc` and `dsbc-cmp-flags` programs from `docs/64doc.txt` at test time and runs them. They pass with RTS to a sentinel, covering every A/operand/carry combination.
  - S3 `tests/robustness.rs`: every legal opcode runs without halting.
- Finding: the C pseudo-code for decimal ADC in `64doc` carries out of the low nybble before the BCD fix-up, which would make `09+01` give `00`. The embedded test programs are the oracle; the code follows the standard NMOS algorithm (also used by VICE), and they pass.
- Mutation checks, each caught by a red test: dropping the RMW dummy write, the abs,X RMW fix-up, the branch page penalty, the branch condition, the JMP-ind page wrap, the PHP B bits, the PLP B-off, BRK setting I, the RTS increment, decimal ADC low fix-up and N, the decimal SBC high fix-up, the ROL carry-in, and the PLA flags.

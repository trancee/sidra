# Add the RMW, stack, branch, jump and decimal-mode opcodes

Type: slice
Status: open
Label: ready-for-agent
Milestone: M1
Blocked by: [10-m1-cpu-core.md](10-m1-cpu-core.md)

## What

Add read-modify-write with the double write, branches (taken and page-crossing timing), JSR/RTS/RTI/BRK, the stack opcodes, and NMOS decimal-mode ADC/SBC.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The RMW traces show the dummy write of the old value before the new one.
- [ ] Branch traces cover not taken, taken, and taken with a page cross.
- [ ] Decimal-mode results and the NMOS-defined flags match `docs/64doc.txt` for every A/operand/carry combination (exhaustive test).
- [ ] Every legal opcode is now implemented.
- [ ] Opcode decode uses a 256-entry table generated at compile time from the `const fn` match, which stays the single source of truth (decided after PR #9). A throwaway A/B on random programs measured native mixed 5.2 → 4.4 ns/cycle and wasm under Node 6.2 → 5.8 ns/cycle, with implied-only unchanged. All S1–S3 tests stay green.

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)

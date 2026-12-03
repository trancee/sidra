# Implement every illegal opcode, including the RDY-sensitive ones

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M1
Blocked by: [11-m1-cpu-control.md](11-m1-cpu-control.md)

## What

Implement all illegal opcodes from `docs/65xx_ill.txt`. ANE/LXA and SHA/SHX/SHY/TAS take the RDY state from the bus so that VIC DMA can affect them. JAM halts the CPU without panicking the host.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Every one of the 256 opcodes has a cycle-trace test.
- [x] The ANE/LXA magic constant is defined in one place with a citation. M2's T1 testprogs fix its final value (spec §3.1).
- [x] SHA/SHX/SHY/TAS show the `&(H+1)` drop-off when RDY goes low at the documented cycle (test with a scripted RDY bus).
- [x] JAM stops instruction fetch and is observable by the caller.

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)

## Resolution

- `decode_opcode` maps every opcode except the 12 JAMs. `tests/trace.rs` has a cycle trace for all 256 opcodes, and a guard test fails if one is missing.
- (Superseded by issue 23: one `MAGIC = $EE`.) `ANE_MAGIC` (`$EF`), `LXA_MAGIC` (`$EE`) and `RDY_MAGIC` (`$EE`) lived together in `crates/sidra-cpu/src/lib.rs` with one doc block citing VICE `6510core.c` and spec §3.1. M2's T1 testprogs settle the final values.
- `Bus::rdy()` defaults to `true` and is only sampled, with no stalls yet (issue 13 adds those). It is sampled before the operand fetch for ANE/LXA, and before the fix-up dummy read (the cycle before the write) for SHA/SHX/SHY/TAS. With RDY low the `& (H+1)` is dropped. On a page crossing, the stored value also replaces the address high byte. `tests/rdy.rs` covers this with a scripted RDY bus.
- JAM latches `halted()`. Each later cycle re-reads the byte after the opcode, so there is still one bus access per cycle.
- RRA, ISC and DCP reuse ADC, SBC and CMP, so they inherit NMOS decimal mode. The `64doc` oracles `droradc`, `dincsbc` and `dincsbc-deccmp` pass. `sbx` and `vsbx` are `#[ignore]` (about 22 s in release) and run in the M1 gate.
- A hand mutation sweep (19 mutants: magics, RDY drop-off, page-cross high byte, ARR flags and fix-ups, SBX, NOP-vs-BIT, combo wiring, TAS S) kills every mutant except one equivalent mutant, which was removed.

# Run the Dormann suites on a bare 64K bus

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M1
Blocked by: [12-m1-cpu-illegal.md](12-m1-cpu-illegal.md), [13-m1-cpu-interrupts.md](13-m1-cpu-interrupts.md)

## What

Add a harness that loads the committed Dormann `.bin` files onto a flat 64K bus and runs them. The harness wires a feedback port for the interrupt test, and the suites are hooked into T1 in `verify`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] A test passes when the PC traps at the success label parsed from its `.lst`. Any other self-loop fails and reports the PC.
- [x] `6502_decimal_test` checks only the NMOS-defined flags.
- [x] `6502_interrupt_test` drives IRQ and NMI through the harness feedback port.
- [x] `65C02_extended_opcodes_test` is skipped because `verification/suites.toml` excludes it.
- [x] All three in-scope tests pass in `cargo test` and in `cargo xtask verify` T1.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
- ../../../verification/suites.toml

## Resolution

- The harness lives in xtask: `xtask/src/t1/dormann.rs`, and xtask now depends on `sidra-cpu`. `cargo xtask verify t1` runs it in-process. `xtask/tests/dormann.rs` runs the suites under `cargo test`; the three real suites take about 3 s in a debug build.
- Everything comes from the listing (`Listing`): the `.bin` is loaded at the first assembled address, the entry is `start` (or the load address), and the end condition is either:
  - the `jmp *` the first `success` invocation expands to (functional `$3469`, interrupt `$06F5`), or
  - `DONE` plus `ERROR` for the decimal test (`$024B`, `$000B`).

  The feedback port is `I_port` (`$BFFC`).
- Run verdicts:
  - **Pass**: the trap is reached, or `DONE` is reached with `ERROR` clear.
  - **Fail{pc}**: any other self-loop between instruction boundaries, a JAM (reported at the opcode), or `DONE` with `ERROR` set.
  - **Timeout**: the 200M-cycle budget (`BUDGET`) runs out.
- The decimal test's own config (`chk_n`, `chk_v` and `chk_z` = 0, `cputype` = 0) is checked from the listing.
- Feedback port: bit 0 drives IRQ and bit 1 drives NMI (set = asserted). It reads back the last write, and the lines follow from the write cycle on. It starts cleared, as after a reset; the image holds `$FF` there, which would otherwise latch an NMI on the first cycle.
- NMOS divergence (decided with the user: "both"). In the final overlapping NMI/IRQ/BRK phase, the NMI hijacks the BRK, as on a real NMOS 6502. This hits two traps the listing documents as "may fail on a real NMOS 6502": `$075C` (the NMI handler sees B=1) and `$06F3` (the BRK is lost).
  - `suites.toml` lists them as `dormann.nmos_traps`.
  - T1 requires the unpatched run to stop at `$075C`, and a run with both replaced by NOPs (`Program::nop_trap`, which only accepts branch-to-self) to pass.
- `verify t1` writes one line per suite to `.cache/verify/t1.txt`, plus `excluded (<reason>)` for `65C02_extended_opcodes_test` from `suites.toml`. Any failure still records every line, then fails the run with the full report.
- A hand mutation sweep of the harness: 16 of 16 mutants were eventually killed.
  - Two survivors were simplified away as equivalent: the label "flush" guard, and the special case for full-image loads.
  - A `nop_trap` rejection test was added for the third.

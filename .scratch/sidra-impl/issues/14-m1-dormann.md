# Run the Dormann suites on a bare 64K bus

Type: slice
Status: open
Label: ready-for-agent
Milestone: M1
Blocked by: [12-m1-cpu-illegal.md](12-m1-cpu-illegal.md), [13-m1-cpu-interrupts.md](13-m1-cpu-interrupts.md)

## What

Add a harness that loads the committed Dormann `.bin` files onto a flat 64K bus and runs them. The harness wires a feedback port for the interrupt test, and the suites are hooked into T1 in `verify`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] A test passes when the PC traps at the success label parsed from its `.lst`. Any other self-loop fails and reports the PC.
- [ ] `6502_decimal_test` checks only the NMOS-defined flags.
- [ ] `6502_interrupt_test` drives IRQ and NMI through the harness feedback port.
- [ ] `65C02_extended_opcodes_test` is skipped because `verification/suites.toml` excludes it.
- [ ] All three in-scope tests pass in `cargo test` and in `cargo xtask verify` T1.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
- ../../../verification/suites.toml

# Run the Lorenz suite with LOAD and GETIN traps

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [22-m2-cold-boot.md](22-m2-cold-boot.md), [20-m2-cia-races.md](20-m2-cia-races.md)

## What

After a cold boot, run each Lorenz PRG on its own with ROMs from the normal ROM lookup (default `files/ROM/`). Hook the suite into T1 in `verify`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] A PRG passes when the KERNAL `LOAD` trap at `$FFD5` fires. It fails on a `GETIN` wait at `$FFE4` or at the cycle limit.
- [ ] `CHROUT` (`$FFD2`) output is captured and shown for failures.
- [ ] `branchwrap` is skipped per `verification/suites.toml`.
- [ ] Every other Lorenz test passes, and the ANE/LXA constant is final and cited.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
- ../../../verification/suites.toml

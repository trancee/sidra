# Add the VICE testprog runner and sidra test

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [22-m2-cold-boot.md](22-m2-cold-boot.md), [20-m2-cia-races.md](20-m2-cia-races.md)

## What

Run the VICE exitcode testprogs from the cached, pinned export: pass/fail comes from `$D7FF`, and cycle limits and options from `testbench/x64sc-testlist.txt` (the export has no `c64-testlist.in`). Add the minimal `sidra-cli` crate with the `sidra test` command and its exit codes. Fill the `[vice-testprogs]` exclusions in `verification/suites.toml` with the D64-only tests.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `sidra test PRG` returns 0 on pass, 1 on fail and 4 at the cycle limit (CLI tests).
- [x] The runner runs every CPU, CIA and interrupt exitcode test on both the old and the new CIA. VIC screenshot, analyzer and interactive tests are not run.
- [x] Every D64-only test is listed under `[vice-testprogs]` with the reason "out of scope: needs disk; disk emulation out of scope".
- [x] ~~All remaining CPU, CIA and interrupt tests pass; the CIA pipeline and `$01` latency values are final and cited in code.~~ Moved to [81](81-m2-cia-tod.md), [82](82-m2-cia-serial-port.md), [83](83-m2-unstable-stores.md) and [84](84-m2-testprog-stragglers.md).

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §3.2 Bus, PLA and $01 port (sidra-machine)](../../sid-emulation/spec.md#32-bus-pla-and-01-port-sidra-machine)
- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Verification strategy](../../sid-emulation/issues/08-verification-and-acceptance.md)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)

## Resolution

`verify t1` runs 534 VICE rows: 373 pass and 161 fail, tracked in issues 81 to 84. Every disk image the testlist mounts (28) and `CPU/cpuport/initvalue.crt` are excluded as out of scope.

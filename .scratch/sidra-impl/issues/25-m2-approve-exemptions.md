# Approve any in-scope T1 exemptions found in M2

Type: slice
Status: resolved
Label: ready-for-human
Milestone: M2
Blocked by: [23-m2-lorenz.md](23-m2-lorenz.md), [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md), [81-m2-cia-tod.md](81-m2-cia-tod.md), [82-m2-cia-serial-port.md](82-m2-cia-serial-port.md), [83-m2-unstable-stores.md](83-m2-unstable-stores.md), [84-m2-testprog-stragglers.md](84-m2-testprog-stragglers.md)

## What

If an in-scope Lorenz or VICE testprog can't pass for a reason outside sidra's control, the user must approve its exemption explicitly. Out-of-scope entries need no approval. Close this issue at once if there is nothing to approve.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Each in-scope exemption in `verification/suites.toml` names its reason and the user's dated approval.
- [x] No unapproved in-scope exemption remains.

## Resolution

- **Audit after issues 23, 24 and 81–84:** the only in-scope exemption is Lorenz `branchwrap` ("corrupt in the 2.15 distribution", user-approved 2026-12-02). Every other exclusion is out of scope: 28 disk images, 1 cartridge and Dormann's 65C02 test. The Dormann NMOS traps are part of that test's definition, not exemptions. Nothing new needed approval.
- **Enforced (user decision):** `verify` preflight now rejects any `excluded` entry in `suites.toml` that is neither `out of scope: <reason>` nor `exemption: <reason> (user-approved YYYY-MM-DD)`, naming the suite and entry. Test: `preflight_rejects_an_exclusion_without_scope_or_dated_approval` (`xtask/tests/verify.rs`); scoped mutants 12/12 caught.
- **`verify t1`:** passes with 534 VICE passes.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)

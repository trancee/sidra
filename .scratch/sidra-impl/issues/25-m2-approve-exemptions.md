# Approve any in-scope T1 exemptions found in M2

Type: slice
Status: open
Label: ready-for-human
Milestone: M2
Blocked by: [23-m2-lorenz.md](23-m2-lorenz.md), [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md), [81-m2-cia-tod.md](81-m2-cia-tod.md), [82-m2-cia-serial-port.md](82-m2-cia-serial-port.md), [83-m2-unstable-stores.md](83-m2-unstable-stores.md), [84-m2-testprog-stragglers.md](84-m2-testprog-stragglers.md)

## What

If an in-scope Lorenz or VICE testprog can't pass for a reason outside sidra's control, the user must approve its exemption explicitly. Out-of-scope entries need no approval. Close this issue at once if there is nothing to approve.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Each in-scope exemption in `verification/suites.toml` names its reason and the user's dated approval.
- [ ] No unapproved in-scope exemption remains.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)

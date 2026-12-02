# Add the cargo xtask verify skeleton

Type: slice
Status: open
Label: ready-for-agent
Milestone: M0
Blocked by: [02-m0-workspace.md](02-m0-workspace.md), [04-m0-oracles-toml.md](04-m0-oracles-toml.md), [05-m0-vice-testprogs.md](05-m0-vice-testprogs.md)

## What

Add `cargo xtask verify` with one entry per tier (T0, T1, T2) plus the browser smoke test. Each entry reports "not implemented" until its milestone fills it in. The command already fetches cached testprogs and checks the pinned oracle tools.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `cargo xtask verify` checks every oracle and suite against `oracles.toml` and `suites.toml` and fails on a mismatch or a missing tool.
- [ ] Each tier can be run on its own and reports a skip with a reason while unimplemented.
- [ ] `verify` is cancellable and leaves no partial results behind (Q11).
- [ ] `cargo xtask fit` exists as a stub that is not called by `verify`.

## Spec references

- [spec §4.7 Verification entry point](../../sid-emulation/spec.md#47-verification-entry-point)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Verification strategy](../../sid-emulation/issues/08-verification-and-acceptance.md)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)

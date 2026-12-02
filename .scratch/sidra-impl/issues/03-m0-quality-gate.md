# Add the fmt, clippy and coverage job

Type: slice
Status: open
Label: ready-for-agent
Milestone: M0
Blocked by: [02-m0-workspace.md](02-m0-workspace.md)

## What

Add one scripted job that runs `cargo fmt --check`, clippy with warnings denied, and `cargo llvm-cov` line and region coverage for the core crates.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The job fails on unformatted code, on any clippy warning, and on core-crate line or region coverage below 100 % (U3).
- [ ] A red-then-green check shows each failure mode is detected: an uncovered line in a core crate fails the job.
- [ ] The job runs from a single documented command and passes on the empty workspace.

## Spec references

- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)

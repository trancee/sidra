# Add the fmt, clippy and coverage job

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M0
Blocked by: [02-m0-workspace.md](02-m0-workspace.md)

## What

Add one scripted job that runs `cargo fmt --check`, clippy with warnings denied, and `cargo llvm-cov` line and region coverage for the core crates.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The job fails on unformatted code, on any clippy warning, and on core-crate line or region coverage below 100 % (U3).
- [x] A red-then-green check shows each failure mode is detected: an uncovered line in a core crate fails the job.
- [x] The job runs from a single documented command and passes on the empty workspace.

## Resolution

- `cargo xtask quality` (`xtask::check_quality`) runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo llvm-cov --fail-under-lines 100 --fail-under-regions 100` on `CORE_CRATES`; errors carry the stage prefix `fmt:`, `clippy:` or `coverage:`.
- `xtask/tests/quality.rs` drives three fixture workspaces (unformatted, clippy warning, uncovered line at 72.73 % lines), each red then green, and checks that the real repo passes.
- Core crates with no functions yet report "no coverage data found"; that case counts as vacuously covered.
- `.github/workflows/ci.yml` runs `check`, `quality` and `cargo test --workspace` on `ubuntu-latest`, with actions pinned by SHA. Coverage excludes `xtask`, `sidra-cli` and `sidra-web` (U3), as recorded in `AGENTS.md`.

## Spec references

- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)

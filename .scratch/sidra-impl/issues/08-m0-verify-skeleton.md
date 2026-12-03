# Add the cargo xtask verify skeleton

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M0
Blocked by: [02-m0-workspace.md](02-m0-workspace.md), [04-m0-oracles-toml.md](04-m0-oracles-toml.md), [05-m0-vice-testprogs.md](05-m0-vice-testprogs.md)

## What

Add `cargo xtask verify` with one entry per tier (T0, T1, T2) plus the browser smoke test. Each entry reports "not implemented" until its milestone fills it in. The command already fetches cached testprogs and checks the pinned oracle tools.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `cargo xtask verify` checks every oracle and suite against `oracles.toml` and `suites.toml` and fails on a mismatch or a missing tool.
- [x] Each tier can be run on its own and reports a skip with a reason while unimplemented.
- [x] `verify` is cancellable and leaves no partial results behind (Q11).
- [x] `cargo xtask fit` exists as a stub that is not called by `verify`.

## Spec references

- [spec §4.7 Verification entry point](../../sid-emulation/spec.md#47-verification-entry-point)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Verification strategy](../../sid-emulation/issues/08-verification-and-acceptance.md)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)

## Resolution

- `xtask::verify::preflight(root)` re-checks, without building anything:
  - the SHA-256 of the three oracle tarballs (`.tools/src`);
  - the testprogs tree hash (fetched if missing) and the fetched suite files (`suites.toml`, fetched if missing);
  - the committed suites against git (`git status --porcelain`);
  - the tool versions: `sidplayfp --version` lines 1–2 must be `sidplayfp 2.16.2` and `libsidplayfp 2.16.1`. `vsid` must exist, and `c1541 -version` must report `(VICE 3.10)`, because the headless `vsid -version` fails on `argv[0]` and prints no version.
  
  Every miss names the file and hints `cargo xtask oracles`.
- `xtask::verify::{tiers, run}`:
  - T0 (M3), T1 (M1), T2 (M5) and browser (M9) each report `verify <tier>: skipped (not implemented until Mn)`.
  - Results are written as `.cache/verify/<tier>.part`, then renamed to `.txt`.
  - Leftover `.part` files are removed at start and on cancel; a cancelled run returns `cancelled` (Q11).
- CLI: `cargo xtask verify [t0|t1|t2|browser]` (exit 2 with usage on an unknown tier), `cargo xtask fit [--check]` (stub, exit 0, never called by `verify`). `XTASK_ROOT` points the binary at a fixture workspace.
- Tests: `xtask/tests/verify.rs` has 14 tests, split across S1 preflight (6), S2 tier runner (4) and S3 CLI (4). Mutation checks (no dirty-suite check, no libsidplayfp check, no vsid check, no cancel check, no startup cleanup) each turn a test red.
- A real `cargo xtask verify` on a warm cache takes about 1 s.

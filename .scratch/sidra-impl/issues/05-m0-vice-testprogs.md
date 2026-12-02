# Build VICE from a pinned tarball and fetch the pinned testprogs and nestest

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M0
Blocked by: [04-m0-oracles-toml.md](04-m0-oracles-toml.md)

## What

Extend the installer to build VICE 3.10 (reSID only) from a SHA-256-pinned source tarball. It must also export the VICE testprogs at the pinned SVN revision and check the SHA-256 of the exported tarball. Finally it fetches nestest as listed in `verification/suites.toml`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `oracles.toml` records VICE 3.10 (tarball SHA-256) and the testprogs (SVN revision plus exported-tarball SHA-256). The installer rejects mismatches.
- [x] `vsid -sounddev dump` and `-sounddev wav -soundarg` work from the installed VICE; `-seed 1` gives byte-identical output across two runs (test).
- [x] The testprogs land in a gitignored `.cache/` directory and nestest in `.cache/suites/nestest/`, both hash-verified.
- [x] Rerunning the installer with everything cached does no network access.

## Resolution

- **User decisions (2026-12-02):**
  - Pin the testprogs by **tree hash** (SHA-256 of the sorted `shasum -a 256` manifest) instead of an exported-tarball hash, because tar output isn't reproducible.
  - Export only the **subset** the gates use: `CPU`, `CIA`, `interrupts`, `SID`, `vsid` and the `x64sc`/`vsid` testlists. That's 1,219 files and 19 MB, instead of 453 MB / 11,513 files and a 6-minute export.
  - **Brew only on macOS**, and only for missing formulas; other systems must have the tools on `PATH`, and the installer lists any that are missing.
  - Spec §4.1 and §4.2 are amended to match.
- `verification/oracles.toml` gains `[vice]` (3.10; the tarball SHA-256 matches brew's formula checksum) and `[testprogs]` (r46460, paths, `tree_sha256`).
- `cargo xtask oracles`:
  - verifies the sidplayfp, libsidplayfp and VICE tarballs;
  - then ensures the tools;
  - then exports and tree-verifies the testprogs into `.cache/vice-testprogs-r46460/` and fetches the `suites.toml` files (nestest) into `.cache/suites/nestest/`;
  - then builds VICE headless with `--without-fastsid` into `.tools/vice-3.10/`.
- `render-vice.sh` and `oracle-probes.sh` now use `.tools/vice-3.10/bin/vsid`.
- Tests (`xtask/tests/oracles.rs`):
  - VICE and testprogs pins;
  - the tree hash accepts the `shasum` literal and rejects a tampered file;
  - a tampered nestest file is rejected;
  - a tampered VICE tarball fails before anything is built.
  - Ignored (manual): the clean install, including `vsid -seed 1` `dump` and `wav` byte-identical across two runs (168 s), and the cached rerun with failing `curl`/`svn`/`brew install` stubs. Mutation check: deleting a cached nestest file makes the rerun test red.

## Spec references

- [spec §4.2 Oracles and pinned versions](../../sid-emulation/spec.md#42-oracles-and-pinned-versions)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
- ../../../verification/suites.toml

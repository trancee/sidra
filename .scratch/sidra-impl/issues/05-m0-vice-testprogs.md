# Build VICE from a pinned tarball and fetch the pinned testprogs and nestest

Type: slice
Status: open
Label: ready-for-agent
Milestone: M0
Blocked by: [04-m0-oracles-toml.md](04-m0-oracles-toml.md)

## What

Extend the installer to build VICE 3.10 (reSID only) from a SHA-256-pinned source tarball. It must also export the VICE testprogs at the pinned SVN revision and check the SHA-256 of the exported tarball. Finally it fetches nestest as listed in `verification/suites.toml`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `oracles.toml` records VICE 3.10 (tarball SHA-256) and the testprogs (SVN revision plus exported-tarball SHA-256). The installer rejects mismatches.
- [ ] `vsid -sounddev dump` and `-sounddev wav -soundarg` work from the installed VICE; `-seed 1` gives byte-identical output across two runs (test).
- [ ] The testprogs land in a gitignored `.cache/` directory and nestest in `.cache/suites/nestest/`, both hash-verified.
- [ ] Rerunning the installer with everything cached does no network access.

## Spec references

- [spec §4.2 Oracles and pinned versions](../../sid-emulation/spec.md#42-oracles-and-pinned-versions)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
- ../../../verification/suites.toml

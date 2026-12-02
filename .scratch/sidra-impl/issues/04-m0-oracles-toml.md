# Pin the oracles in verification/oracles.toml and verify them in the installer

Type: slice
Status: open
Label: ready-for-agent
Milestone: M0
Blocked by: [02-m0-workspace.md](02-m0-workspace.md)

## What

Create `verification/oracles.toml` recording the version, source and SHA-256 of every oracle. Make the installer verify each artifact before it builds anything into `.tools/`. This slice covers sidplayfp/libsidplayfp and the Python venv; VICE and the testprogs follow in [05-m0-vice-testprogs.md](05-m0-vice-testprogs.md).

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `oracles.toml` records sidplayfp 2.16.2 and libsidplayfp 2.16.1 (source tarball SHA-256) and the Python venv pins (numpy 2.3.5, scipy 1.16.3, `python@3.13`).
- [ ] A tarball whose SHA-256 differs from `oracles.toml` makes the installer fail with a clear error before building (test with a tampered hash).
- [ ] A clean install builds sidplayfp into `.tools/sidplayfp-2.16.2/` and runs the pinned T2 render command from spec §4.2.
- [ ] Brew `libsidplayfp` 3.x is never used.

## Spec references

- [spec §4.2 Oracles and pinned versions](../../sid-emulation/spec.md#42-oracles-and-pinned-versions)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Calibrating T2 audio tolerances against the reference oracles](../../sid-emulation/issues/13-calibrating-t2-audio-tolerances.md)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
- ../../../scripts/t2-calibrate/README.md

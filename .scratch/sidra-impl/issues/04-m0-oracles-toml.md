# Pin the oracles in verification/oracles.toml and verify them in the installer

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M0
Blocked by: [02-m0-workspace.md](02-m0-workspace.md)

## What

Create `verification/oracles.toml` recording the version, source and SHA-256 of every oracle. Make the installer verify each artifact before it builds anything into `.tools/`. This slice covers sidplayfp/libsidplayfp and the Python venv; VICE and the testprogs follow in [05-m0-vice-testprogs.md](05-m0-vice-testprogs.md).

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `oracles.toml` records sidplayfp 2.16.2 and libsidplayfp 2.16.1 (source tarball SHA-256) and the Python venv pins (numpy 2.3.5, scipy 1.16.3, `python@3.13`).
- [x] A tarball whose SHA-256 differs from `oracles.toml` makes the installer fail with a clear error before building (test with a tampered hash).
- [x] A clean install builds sidplayfp into `.tools/sidplayfp-2.16.2/` and runs the pinned T2 render command from spec §4.2.
- [x] Brew `libsidplayfp` 3.x is never used.

## Resolution

- `verification/oracles.toml` pins sidplayfp 2.16.2 and libsidplayfp 2.16.1 (release-tarball URL and SHA-256) and the T2 venv (`python@3.13`, `numpy==2.3.5`, `scipy==1.16.3`).
- The installer moved to `cargo xtask oracles` (`xtask::oracles::install`); `scripts/t2-calibrate/install.sh` is now a wrapper. It downloads and verifies **both** tarballs before running brew, `tar`, `configure` or `make`.
- sidplayfp is configured with `PKG_CONFIG_LIBDIR` pointing only at the local prefix, and libsidplayfp with `--disable-shared`, so brew's libsidplayfp 3.x can't be picked up.
- Tests (`xtask/tests/oracles.rs`):
  - the pins load;
  - SHA-256 is accepted (FIPS 180-2 "abc" vector) and rejected (tampered);
  - a tampered tarball fails install with nothing extracted or built (mutation check: dropping the verify call turns this red);
  - `#[ignore]` clean install into a fresh root: builds sidplayfp, renders Cybernoid with the pinned §4.2 command (exactly 60 s at 48 kHz), and `otool -L`/`ldd` show no libsidplayfp. It passed locally in 73 s.

## Spec references

- [spec §4.2 Oracles and pinned versions](../../sid-emulation/spec.md#42-oracles-and-pinned-versions)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Calibrating T2 audio tolerances against the reference oracles](../../sid-emulation/issues/13-calibrating-t2-audio-tolerances.md)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
- ../../../scripts/t2-calibrate/README.md

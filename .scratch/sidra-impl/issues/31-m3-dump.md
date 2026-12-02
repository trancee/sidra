# Add sidra dump with a versioned format

Type: slice
Status: open
Label: ready-for-agent
Milestone: M3
Blocked by: [30-m3-tune-loading.md](30-m3-tune-loading.md)

## What

Add the `sidra dump` command. It writes the observer's SID-write stream with a chip-index column, or in VICE's format with `--vice-compat`. The format follows the pinned VICE dump copy in `docs/` and carries a versioned schema.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `sidra dump TUNE` writes `(cycle, chip, register, value)` lines; `--vice-compat` drops the chip column and matches the pinned VICE dump format (C10).
- [ ] The output declares its schema version (C6).
- [ ] Malformed tunes give exit code 3 and a clear message.
- [ ] U10 tests cover the writer and any reader used by T0.

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)

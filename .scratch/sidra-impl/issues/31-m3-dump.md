# Add sidra dump with a versioned format

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M3
Blocked by: [30-m3-tune-loading.md](30-m3-tune-loading.md)

## What

Add the `sidra dump` command. It writes the observer's SID-write stream with a chip-index column, or in VICE's format with `--vice-compat`. The format follows the pinned VICE dump copy in `docs/` and carries a versioned schema.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `sidra dump TUNE` writes `(cycle, chip, register, value)` lines; `--vice-compat` drops the chip column and matches the pinned VICE dump format (C10).
- [x] The output declares its schema version (C6).
- [x] Malformed tunes give exit code 3 and a clear message.
- [x] U10 tests cover the writer and any reader used by T0.

## Resolution

- `sidra_machine::dump` (`no_std`): `Record`, the `Dump` observer, `write`/`read` for the native format and `write_vice`/`read_vice` for VICE's. The writers take any `core::fmt::Write`.
- Native format, version 1 (C6): the header `sidra-dump 1`, then `<cycle> <chip> <register> <value>` in decimal, with cycles counted from the load.
- `--vice-compat` is exactly the pinned VICE format (C10): no header, `<delta> <register> <value>`, chips folded onto one register range, first delta from the load.
- The readers reject a missing header, an unsupported version, wrong field counts, non-numbers, out-of-range values, cycles that don't increase, VICE delta overflow and a missing final line feed, each with its line number (U10). `read_vice` is the reader T0 needs for `vsid` output.
- `sidra dump TUNE [-s N] [--clock pal|ntsc] [--model 6581|8580] [--duration S] [-o FILE] [--vice-compat] [--roms DIR]`. A bad tune, an RSID, a missing song or bad ROMs exit with 3 and `sidra: <path>: <reason>`. A bad `--duration` exits with 2; a boot failure with 1.
- Manual check against the pinned `vsid` on Cybernoid, 1 s: after the first play call, all 869 writes match gap for gap. `vsid` adds one `$D418=15` write from its own driver before init, and the init-to-first-play gap differs. Both are for T0 (issue 32) to settle.

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)

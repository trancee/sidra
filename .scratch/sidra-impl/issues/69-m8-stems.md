# Expose stems in the API and sidra render --stems

Type: slice
Status: open
Label: ready-for-agent
Milestone: M8
Blocked by: [67-m8-multi-sid.md](67-m8-multi-sid.md)

## What

Expose each chip's mono output before panning and add `--stems` (one WAV per chip).

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The API returns one Stem per chip, and their panned mix equals `render` output (test).
- [ ] `--stems` writes one WAV per chip (CLI test).

## Spec references

- [spec §3.11 Multi-SID mixing and output layout (sidra-player)](../../sid-emulation/spec.md#311-multi-sid-mixing-and-output-layout-sidra-player)
- [spec §2.2 Public API](../../sid-emulation/spec.md#22-public-api)
- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [Multi-SID mixing and output channel layout](../../sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)

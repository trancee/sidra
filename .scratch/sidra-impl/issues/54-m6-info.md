# Add sidra info with a versioned JSON schema

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [53-m6-songlengths.md](53-m6-songlengths.md)

## What

Implement `sidra info` with the contents of spec §3.14 and `--json` with a stable, versioned schema.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Human output and `--json` contain the header fields, MD5, load range, driver location, SID addresses, models and panning, and per-subtune lengths with sources.
- [ ] The JSON declares its schema version (C6), and a schema test guards it.

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)

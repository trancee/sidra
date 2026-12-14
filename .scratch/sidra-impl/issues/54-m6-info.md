# Add sidra info with a versioned JSON schema

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M6
Blocked by: [53-m6-songlengths.md](53-m6-songlengths.md)

## What

Implement `sidra info` with the contents of spec §3.14 and `--json` with a stable, versioned schema.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Human output and `--json` contain the header fields, MD5, load range, driver location, SID addresses, models and panning, and per-subtune lengths with sources.
- [x] The JSON declares its schema version (C6), and a schema test guards it.

## Spec references

- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [CLI UX details for sidra play/render/info](../../sid-emulation/issues/21-cli-ux-details.md)

## Progress

Resolved on `feat/54-info`.

- `sidra info TUNE [--json] [--songlengths PATH]`: aligned text, or pretty JSON (serde + serde_json in `sidra-cli` only, with info-specific structs so the schema is decoupled from library types).
- JSON `"schema": 1`, documented in `docs/info_json_schema.md`; exact golden tests guard both outputs.
- No ROMs needed: `sidra_machine::psid::driver_page` (now public) computes the driver page from the header; RSID → `null`, the `$04` fallback is a warning.
- Panning: the v5 hint (`null` before v5) and each chip's effective pan (0.0 until M8).
- Lengths: the same database search and exit 3 as `render`; unknown → `null` with source `default`.
- Parse and driver warnings and each subtune's speed are included.
